//! Rutas de `flota` de principio a fin, contra una MariaDB real (RF-36, RF-137; RN-01;
//! PI-25, PI-26).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); los usuarios, las
//! fichas, los vehículos, los talleres, las facturas y los avisos de prueba se borran al empezar y
//! al terminar.

use std::sync::Arc;

use api::estado::{EstadoApp, InfoModulo};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use chrono::{Days, Utc};
use flota::servicio::ServicioFlota;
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
const FLOTA: &str = "/api/v1/flota";

async fn limpiar(pool: &MySqlPool) {
    let mut conn = pool.acquire().await.expect("conexión");
    for sql in [
        "DELETE FROM notif_notificacion WHERE usuario_id IN \
         (SELECT id FROM ident_usuario WHERE login LIKE 'prueba-api-flota-%@amason.example')",
        "DELETE a FROM flota_asignacion a JOIN flota_vehiculo v ON v.id = a.vehiculo_id \
         WHERE v.matricula LIKE 'PRB%'",
        "DELETE m FROM flota_mantenimiento m JOIN flota_vehiculo v ON v.id = m.vehiculo_id \
         WHERE v.matricula LIKE 'PRB%'",
        "DELETE FROM flota_vehiculo WHERE matricula LIKE 'PRB%'",
    ] {
        sqlx::query(sql)
            .execute(&mut *conn)
            .await
            .expect("limpieza");
    }
    // Facturas subidas por las cuentas de prueba (ya sin mantenimientos que las citen).
    let facturas: Vec<u64> = sqlx::query_scalar(
        "SELECT DISTINCT v.documento_id FROM docs_version v \
         JOIN ident_usuario u ON u.id = v.subido_por \
         WHERE u.login LIKE 'prueba-api-flota-%@amason.example'",
    )
    .fetch_all(&mut *conn)
    .await
    .expect("facturas");
    for id in facturas {
        sqlx::query("DELETE FROM docs_documento WHERE id = ?")
            .bind(id)
            .execute(&mut *conn)
            .await
            .expect("factura");
    }
    for sql in [
        "DELETE FROM flota_taller WHERE nombre LIKE 'Taller de Prueba%'",
        "DELETE FROM rrhh_empleado WHERE email_corporativo LIKE 'prueba-flota-%@amason.example'",
        "DELETE FROM terceros_direccion WHERE linea1 LIKE 'Calle Flota de Prueba%'",
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login LIKE 'prueba-api-flota-%@amason.example'",
        "DELETE s FROM ident_sesion s JOIN ident_usuario u ON u.id = s.usuario_id \
         WHERE u.login LIKE 'prueba-api-flota-%@amason.example'",
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-api-flota-%@amason.example'",
    ] {
        sqlx::query(sql)
            .execute(&mut *conn)
            .await
            .expect("limpieza");
    }
}

struct Respuesta {
    status: StatusCode,
    cuerpo: Value,
    bytes: Vec<u8>,
}

async fn pedir_con(
    app: &Router,
    metodo: Method,
    ruta: &str,
    token: Option<&str>,
    cuerpo: Body,
    tipo: Option<&str>,
) -> Respuesta {
    let mut peticion = Request::builder().method(metodo).uri(ruta);
    if let Some(t) = token {
        peticion = peticion.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    if let Some(t) = tipo {
        peticion = peticion.header(header::CONTENT_TYPE, t);
    }
    let peticion = peticion.body(cuerpo).expect("petición");
    let r = app.clone().oneshot(peticion).await.expect("respuesta");
    let status = r.status();
    let bytes = to_bytes(r.into_body(), 1 << 20)
        .await
        .expect("cuerpo")
        .to_vec();
    let cuerpo = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Respuesta {
        status,
        cuerpo,
        bytes,
    }
}

async fn pedir(
    app: &Router,
    metodo: Method,
    ruta: &str,
    token: Option<&str>,
    cuerpo: Option<Value>,
) -> Respuesta {
    match cuerpo {
        Some(v) => {
            pedir_con(
                app,
                metodo,
                ruta,
                token,
                Body::from(v.to_string()),
                Some("application/json"),
            )
            .await
        }
        None => pedir_con(app, metodo, ruta, token, Body::empty(), None).await,
    }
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

fn ficha(nombre: &str, dni: &str, repartidor: bool, usuario: Option<&str>) -> Value {
    json!({
        "nombre": nombre,
        "apellidos": "Prueba Ficticia",
        "documento_identidad": dni,
        "email_corporativo": format!("prueba-flota-{}@amason.example", nombre.to_lowercase()),
        "telefono": "600 123 456",
        "direccion": {
            "linea1": "Calle Flota de Prueba 1",
            "codigo_postal": "29001",
            "localidad": "Málaga",
            "provincia": "Málaga",
        },
        "departamento": "LOG",
        "es_repartidor": repartidor,
        "permiso_conducir": if repartidor { Some("B") } else { None },
        "usuario_id": usuario,
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn flota_por_http() {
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
    registro.registrar(notif::ModuloNotif).expect("notif");
    registro.registrar(rrhh::ModuloRrhh).expect("rrhh");
    registro.registrar(puntos::ModuloPuntos).expect("puntos");
    registro.registrar(flota::ModuloFlota).expect("flota");
    let codigos = [
        "ident", "docs", "terceros", "notif", "rrhh", "puntos", "flota",
    ];
    let activos = registro
        .resolver(&codigos.map(str::to_string))
        .expect("resuelve");
    bd::migrar(&pool, &activos).await.expect("migra");
    limpiar(&pool).await;
    let directorio = std::env::temp_dir().join(format!("amason-flota-api-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directorio);
    api::docs::fijar_almacen(docs::almacen::Almacen::new(&directorio));

    let root = "prueba-api-flota-root@amason.example";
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
    let vehiculos = format!("{FLOTA}/vehiculos");

    // --- Sin sesión, 401; con el módulo inactivo, la ruta no existe (ADR-0005).
    let r = pedir(&app, Method::GET, &vehiculos, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let sin_flota = api::router(estado(&["ident", "docs", "terceros", "notif", "rrhh"]));
    let r = pedir(&sin_flota, Method::GET, &vehiculos, None, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Cuentas: administración, Logística, un repartidor y ventas.
    let token_root = entrar(&app, root).await;
    let mut ids = std::collections::HashMap::new();
    for (correo, rol, departamento) in [
        ("prueba-api-flota-admin@amason.example", "ADMIN", "ADM"),
        ("prueba-api-flota-log@amason.example", "LOGISTICA", "LOG"),
        (
            "prueba-api-flota-reparte@amason.example",
            "REPARTIDOR",
            "LOG",
        ),
        ("prueba-api-flota-vende@amason.example", "VENTAS", "VENT"),
    ] {
        let r = pedir(
            &app,
            Method::POST,
            "/api/v1/ident/usuarios",
            Some(&token_root),
            Some(json!({
                "correo": correo,
                "nombre_visible": "Prueba",
                "tipo": "interno",
                "rol": rol,
                "departamento": departamento,
                "contrasena_inicial": CLAVE_INICIAL,
            })),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        ids.insert(correo, r.cuerpo["id"].as_str().expect("id").to_string());
    }
    let admin = entrar(&app, "prueba-api-flota-admin@amason.example").await;
    let logistica = entrar(&app, "prueba-api-flota-log@amason.example").await;
    let reparte = entrar(&app, "prueba-api-flota-reparte@amason.example").await;
    let ventas = entrar(&app, "prueba-api-flota-vende@amason.example").await;
    let cuenta_reparte: u64 = ids["prueba-api-flota-reparte@amason.example"]
        .parse()
        .expect("id");
    let cuenta_log: u64 = ids["prueba-api-flota-log@amason.example"]
        .parse()
        .expect("id");

    // Fichas de RR. HH.: un repartidor enlazado a su cuenta y un administrativo de Logística.
    let r = pedir(
        &app,
        Method::POST,
        "/api/v1/rrhh/empleados",
        Some(&admin),
        Some(ficha(
            "Sergio",
            "12345678Z",
            true,
            Some(&cuenta_reparte.to_string()),
        )),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let sergio = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = pedir(
        &app,
        Method::POST,
        "/api/v1/rrhh/empleados",
        Some(&admin),
        Some(ficha("Marta", "X1234567L", false, None)),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let marta = r.cuerpo["id"].as_str().expect("id").to_string();

    // --- Ventas no ve ni crea vehículos.
    let r = pedir(&app, Method::GET, &vehiculos, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::POST,
        &vehiculos,
        Some(&ventas),
        Some(json!({ "matricula": "PRB0001" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    // --- Logística da de alta un taller y un vehículo; la carga por defecto es 500 kg (PI-25).
    let r = pedir(
        &app,
        Method::POST,
        &format!("{FLOTA}/talleres"),
        Some(&logistica),
        Some(json!({ "nombre": "Taller de Prueba Sur", "telefono": "952 000 000" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let taller = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = pedir(
        &app,
        Method::POST,
        &vehiculos,
        Some(&logistica),
        Some(json!({ "matricula": "PRB" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "matricula");
    let r = pedir(
        &app,
        Method::POST,
        &vehiculos,
        Some(&logistica),
        Some(json!({
            "matricula": "prb 1234",
            "marca": "Furgo",
            "modelo": "Prueba",
            "caracteristicas": ["rampa"],
            "kilometros": 1000,
            "taller_id": taller,
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let furgo = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = pedir(
        &app,
        Method::POST,
        &vehiculos,
        Some(&logistica),
        Some(json!({ "matricula": "PRB-1234" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{vehiculos}/{furgo}"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["matricula"], "PRB1234");
    assert_eq!(r.cuerpo["carga_max_kg"], 500.0);
    assert_eq!(r.cuerpo["situacion"], "disponible");
    assert_eq!(r.cuerpo["taller_nombre"], "Taller de Prueba Sur");
    assert_eq!(r.cuerpo["caracteristicas"], json!(["rampa"]));

    // --- Asignación (RF-36): solo a repartidores; sin solapes; el repartidor recibe un aviso.
    let asignaciones = format!("{FLOTA}/asignaciones");
    let r = pedir(
        &app,
        Method::POST,
        &asignaciones,
        Some(&logistica),
        Some(json!({ "vehiculo_id": furgo, "empleado_id": marta })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{FLOTA}/repartidores"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo
            .as_array()
            .expect("lista")
            .iter()
            .any(|e| e["empleado_id"] == sergio.as_str())
    );
    let r = pedir(
        &app,
        Method::POST,
        &asignaciones,
        Some(&logistica),
        Some(json!({ "vehiculo_id": furgo, "empleado_id": sergio })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["repartidor_ausente"], false);
    let asignacion = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = pedir(
        &app,
        Method::POST,
        &asignaciones,
        Some(&logistica),
        Some(json!({ "vehiculo_id": furgo, "empleado_id": sergio })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let avisos: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notif_notificacion WHERE usuario_id = ? \
         AND evento = 'flota.vehiculo_asignado'",
    )
    .bind(cuenta_reparte)
    .fetch_one(&pool)
    .await
    .expect("avisos");
    assert_eq!(avisos, 1);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{vehiculos}/{furgo}"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.cuerpo["conductor"]["empleado_id"], sergio.as_str());

    // --- «Mi vehículo»: el repartidor ve el suyo; Logística no tiene el permiso.
    let r = pedir(
        &app,
        Method::GET,
        &format!("{FLOTA}/mi-vehiculo"),
        Some(&reparte),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["vehiculo"]["matricula"], "PRB1234");
    assert_eq!(r.cuerpo["asignaciones"][0]["situacion"], "vigente");
    let r = pedir(
        &app,
        Method::GET,
        &format!("{FLOTA}/mi-vehiculo"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    // --- Mantenimiento (RF-137): una avería deja el vehículo en el taller y no se puede
    // asignar; la salida lo deja disponible y apunta kilómetros y próxima ITV.
    let hoy = Utc::now().date_naive();
    let r = pedir(
        &app,
        Method::POST,
        &format!("{FLOTA}/mantenimientos"),
        Some(&logistica),
        Some(json!({
            "vehiculo_id": furgo,
            "taller_id": taller,
            "tipo": "averia",
            "entrada": hoy.to_string(),
            "descripcion": "Ruido en el embrague",
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let averia = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = pedir(
        &app,
        Method::GET,
        &format!("{vehiculos}/{furgo}"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.cuerpo["situacion"], "en_taller");
    let r = pedir(
        &app,
        Method::PATCH,
        &format!("{vehiculos}/{furgo}"),
        Some(&logistica),
        Some(json!({ "situacion": "disponible" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::PATCH,
        &format!("{FLOTA}/mantenimientos/{averia}"),
        Some(&logistica),
        Some(json!({ "salida": (hoy - Days::new(1)).to_string() })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let itv = hoy + Days::new(200);
    let r = pedir(
        &app,
        Method::PATCH,
        &format!("{FLOTA}/mantenimientos/{averia}"),
        Some(&logistica),
        Some(json!({
            "salida": hoy.to_string(),
            "kilometros": 1250,
            "coste_cent": 18000,
            "proxima_itv": itv.to_string(),
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{vehiculos}/{furgo}"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.cuerpo["situacion"], "disponible");
    assert_eq!(r.cuerpo["kilometros"], 1250);
    assert_eq!(r.cuerpo["proxima_itv"], itv.to_string());

    // La factura se archiva en la gestión documental y se descarga.
    let r = pedir_con(
        &app,
        Method::POST,
        &format!("{FLOTA}/mantenimientos/{averia}/factura?nombre=factura-prueba.pdf"),
        Some(&logistica),
        Body::from("%PDF-1.4 factura ficticia"),
        Some("application/pdf"),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{FLOTA}/mantenimientos/{averia}/factura"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.bytes, b"%PDF-1.4 factura ficticia");
    let r = pedir(
        &app,
        Method::GET,
        &format!("{FLOTA}/mantenimientos?vehiculo_id={furgo}"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    assert!(r.cuerpo["datos"][0]["documento_id"].is_string());

    // --- Aviso de la próxima revisión (RF-137): a Logística, una sola vez por fecha.
    let revision = hoy + Days::new(3);
    let r = pedir(
        &app,
        Method::PATCH,
        &format!("{vehiculos}/{furgo}"),
        Some(&logistica),
        Some(json!({ "proxima_revision": revision.to_string() })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let servicio = ServicioFlota::new(pool.clone());
    let avisados = servicio.avisar_mantenimientos(hoy).await.expect("avisos");
    assert!(avisados.contains(&cuenta_log), "{avisados:?}");
    assert!(!avisados.contains(&cuenta_reparte));
    let titulo: String = sqlx::query_scalar(
        "SELECT titulo FROM notif_notificacion WHERE usuario_id = ? \
         AND evento = 'flota.revision_proxima' ORDER BY id DESC LIMIT 1",
    )
    .bind(cuenta_log)
    .fetch_one(&pool)
    .await
    .expect("aviso");
    assert!(titulo.contains("PRB1234"), "{titulo}");
    let otra_vez = servicio.avisar_mantenimientos(hoy).await.expect("avisos");
    assert!(!otra_vez.contains(&cuenta_log), "{otra_vez:?}");

    // --- Baja: no con asignaciones sin terminar; al terminar, sí. Con historial no se elimina.
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("{vehiculos}/{furgo}"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{asignaciones}/{asignacion}/terminar"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{asignaciones}/{asignacion}/terminar"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("{vehiculos}/{furgo}?motivo=Vendida"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{vehiculos}/{furgo}/eliminar"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{vehiculos}/{furgo}/eliminar"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // Un vehículo sin historial, de baja, sí se elimina.
    let r = pedir(
        &app,
        Method::POST,
        &vehiculos,
        Some(&logistica),
        Some(json!({ "matricula": "PRB5678", "carga_max_kg": 650.5 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let otra = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("{vehiculos}/{otra}"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{vehiculos}/{otra}/eliminar"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{vehiculos}/{otra}"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    limpiar(&pool).await;
    let _ = std::fs::remove_dir_all(&directorio);
}
