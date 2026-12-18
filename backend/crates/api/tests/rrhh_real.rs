//! Rutas de `rrhh` de principio a fin, contra una MariaDB real. [PROVISIONAL · PI-112]
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); los usuarios, las
//! fichas, sus direcciones, sus documentos y sus avisos de prueba se borran al empezar y al
//! terminar.

use std::sync::Arc;

use api::estado::{EstadoApp, InfoModulo};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use chrono::{Days, Utc};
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
const EMPLEADOS: &str = "/api/v1/rrhh/empleados";

async fn limpiar(pool: &MySqlPool) {
    // Una sola conexión: la tabla temporal solo existe en la conexión que la crea.
    let mut conn = pool.acquire().await.expect("conexión");
    for sql in [
        "DELETE FROM notif_notificacion WHERE usuario_id IN \
         (SELECT id FROM ident_usuario WHERE login LIKE 'prueba-api-rrhh-%@amason.example')",
        "CREATE TEMPORARY TABLE IF NOT EXISTS tmp_docs_rrhh (id BIGINT UNSIGNED PRIMARY KEY)",
        "DELETE FROM tmp_docs_rrhh",
        "INSERT INTO tmp_docs_rrhh SELECT d.documento_id FROM rrhh_documento d \
         JOIN rrhh_empleado e ON e.id = d.empleado_id \
         WHERE e.email_corporativo LIKE 'prueba-rrhh-%@amason.example'",
        "DELETE d FROM rrhh_documento d JOIN rrhh_empleado e ON e.id = d.empleado_id \
         WHERE e.email_corporativo LIKE 'prueba-rrhh-%@amason.example'",
        "DELETE FROM docs_documento WHERE id IN (SELECT id FROM tmp_docs_rrhh)",
        "DELETE FROM rrhh_empleado WHERE email_corporativo LIKE 'prueba-rrhh-%@amason.example'",
        "DELETE FROM terceros_direccion WHERE linea1 LIKE 'Calle RRHH de Prueba%'",
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login LIKE 'prueba-api-rrhh-%@amason.example'",
        "DELETE s FROM ident_sesion s JOIN ident_usuario u ON u.id = s.usuario_id \
         WHERE u.login LIKE 'prueba-api-rrhh-%@amason.example'",
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-api-rrhh-%@amason.example'",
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

fn ficha(nombre: &str, dni: &str, departamento: &str, usuario: Option<&str>) -> Value {
    json!({
        "nombre": nombre,
        "apellidos": "Prueba Ficticia",
        "documento_identidad": dni,
        "email_corporativo": format!("prueba-rrhh-{}@amason.example", nombre.to_lowercase()),
        "telefono": "600 123 456",
        "direccion": {
            "linea1": "Calle RRHH de Prueba 1",
            "codigo_postal": "29001",
            "localidad": "Málaga",
            "provincia": "Málaga",
        },
        "departamento": departamento,
        "puesto": "Puesto de prueba",
        "es_repartidor": departamento == "LOG",
        "permiso_conducir": if departamento == "LOG" { Some("B") } else { None },
        "usuario_id": usuario,
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn recursos_humanos_por_http() {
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
    let codigos = ["ident", "docs", "terceros", "notif", "rrhh"];
    let activos = registro
        .resolver(&codigos.map(str::to_string))
        .expect("resuelve");
    bd::migrar(&pool, &activos).await.expect("migra");
    limpiar(&pool).await;
    let directorio = std::env::temp_dir().join(format!("amason-rrhh-api-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directorio);
    api::docs::fijar_almacen(docs::almacen::Almacen::new(&directorio));

    let root = "prueba-api-rrhh-root@amason.example";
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

    // --- Sin sesión, 401; con el módulo inactivo, la ruta no existe (ADR-0005).
    let r = pedir(&app, Method::GET, EMPLEADOS, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let sin_rrhh = api::router(estado(&["ident", "docs", "terceros", "notif"]));
    let r = pedir(&sin_rrhh, Method::GET, EMPLEADOS, None, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Cuentas: administración, jefe de logística, repartidor y ventas.
    let token_root = entrar(&app, root).await;
    let mut ids = std::collections::HashMap::new();
    for (correo, rol, departamento) in [
        ("prueba-api-rrhh-admin@amason.example", "ADMIN", "ADM"),
        ("prueba-api-rrhh-jefe@amason.example", "JEFE_DEPTO", "LOG"),
        (
            "prueba-api-rrhh-reparte@amason.example",
            "REPARTIDOR",
            "LOG",
        ),
        ("prueba-api-rrhh-vende@amason.example", "VENTAS", "VENT"),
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
    let admin = entrar(&app, "prueba-api-rrhh-admin@amason.example").await;
    let jefe = entrar(&app, "prueba-api-rrhh-jefe@amason.example").await;
    let reparte = entrar(&app, "prueba-api-rrhh-reparte@amason.example").await;
    let ventas = entrar(&app, "prueba-api-rrhh-vende@amason.example").await;
    let cuenta_reparte = ids["prueba-api-rrhh-reparte@amason.example"].clone();

    // --- Fichas: ventas no puede; datos no válidos, 422; administración da de alta.
    let r = pedir(
        &app,
        Method::POST,
        EMPLEADOS,
        Some(&ventas),
        Some(ficha("Rocio", "12345678Z", "LOG", None)),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = pedir(&app, Method::GET, EMPLEADOS, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::POST,
        EMPLEADOS,
        Some(&admin),
        Some(ficha("Rocio", "12345678A", "LOG", None)),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "documento_identidad");
    let mut sin_permiso = ficha("Rocio", "12345678Z", "LOG", Some(&cuenta_reparte));
    sin_permiso["permiso_conducir"] = Value::Null;
    let r = pedir(
        &app,
        Method::POST,
        EMPLEADOS,
        Some(&admin),
        Some(sin_permiso),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "permiso_conducir");
    let r = pedir(
        &app,
        Method::POST,
        EMPLEADOS,
        Some(&admin),
        Some(ficha("Rocio", "12345678Z", "LOG", Some(&cuenta_reparte))),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let rocio = r.cuerpo["id"].as_str().expect("id").to_string();
    assert!(
        r.cuerpo["codigo"]
            .as_str()
            .expect("código")
            .starts_with("EMP-")
    );
    let r = pedir(
        &app,
        Method::POST,
        EMPLEADOS,
        Some(&admin),
        Some(ficha("Otra", "12345678Z", "ADM", None)),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::POST,
        EMPLEADOS,
        Some(&admin),
        Some(ficha("Manuel", "X1234567L", "ADM", None)),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let manuel = r.cuerpo["id"].as_str().expect("id").to_string();

    // --- La ficha lleva el DNI y su consulta queda en la auditoría (P-05).
    let r = pedir(
        &app,
        Method::GET,
        &format!("{EMPLEADOS}/{rocio}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["documento_identidad"], "12345678Z");
    assert_eq!(r.cuerpo["departamento"], "LOG");
    let (consultas,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE modulo = 'rrhh' AND accion = 'consulta' \
         AND entidad = 'rrhh_empleado' AND entidad_id = ?",
    )
    .bind(&rocio)
    .fetch_one(&pool)
    .await
    .expect("auditoría");
    assert_eq!(consultas, 1);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{EMPLEADOS}/abc"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{EMPLEADOS}?departamento=LOG&es_repartidor=true"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo["datos"]
            .as_array()
            .expect("datos")
            .iter()
            .any(|e| e["id"] == rocio.as_str())
    );
    // Filtro por cuenta enlazada, para abrir la ficha desde «Gestión de cuentas».
    let r = pedir(
        &app,
        Method::GET,
        &format!("{EMPLEADOS}?usuario_id={cuenta_reparte}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["datos"][0]["id"], rocio.as_str());
    let cuenta_ventas = ids["prueba-api-rrhh-vende@amason.example"].clone();
    let r = pedir(
        &app,
        Method::GET,
        &format!("{EMPLEADOS}?usuario_id={cuenta_ventas}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 0, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{EMPLEADOS}?usuario_id=abc"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::PATCH,
        &format!("{EMPLEADOS}/{rocio}"),
        Some(&admin),
        Some(json!({ "puesto": "Repartidora" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);

    // --- El jefe de logística no ve fichas, pero sí horarios de su departamento.
    let r = pedir(&app, Method::GET, EMPLEADOS, Some(&jefe), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let manana = (Utc::now().date_naive() + Days::new(1)).to_string();
    let horario = json!({
        "vigente_desde": manana,
        "turnos": [
            { "dia_semana": 1, "hora_inicio": "08:00", "hora_fin": "15:00" },
            { "dia_semana": 2, "hora_inicio": "08:00", "hora_fin": "15:00" },
        ],
    });
    let r = pedir(
        &app,
        Method::PUT,
        &format!("{EMPLEADOS}/{rocio}/horario"),
        Some(&jefe),
        Some(horario.clone()),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::PUT,
        &format!("{EMPLEADOS}/{manuel}/horario"),
        Some(&jefe),
        Some(horario),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::PUT,
        &format!("{EMPLEADOS}/{rocio}/horario"),
        Some(&jefe),
        Some(json!({
            "vigente_desde": manana,
            "turnos": [
                { "dia_semana": 1, "hora_inicio": "08:00", "hora_fin": "15:00" },
                { "dia_semana": 1, "hora_inicio": "14:00", "hora_fin": "18:00" },
            ],
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::GET,
        &format!("/api/v1/rrhh/horarios?fecha={manana}"),
        Some(&jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let horarios = r.cuerpo["datos"].as_array().expect("datos");
    assert!(horarios.iter().all(|h| h["departamento"] == "LOG"));
    let suyo = horarios
        .iter()
        .find(|h| h["empleado_id"] == rocio.as_str())
        .expect("su horario");
    assert_eq!(suyo["minutos_semanales"], 14 * 60);
    assert!(suyo.get("documento_identidad").is_none());

    // --- La repartidora ve su ficha y pide vacaciones; administración recibe el aviso.
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/rrhh/mi-ficha",
        Some(&reparte),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["empleado"]["id"], rocio.as_str());
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/rrhh/mi-ficha",
        Some(&ventas),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    let hoy = Utc::now().date_naive();
    let desde = (hoy + Days::new(10)).to_string();
    let hasta = (hoy + Days::new(14)).to_string();
    let r = pedir(
        &app,
        Method::POST,
        "/api/v1/rrhh/mi-ficha/ausencias",
        Some(&reparte),
        Some(json!({ "tipo": "vacaciones", "desde": desde, "hasta": hasta })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let vacaciones = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = pedir(
        &app,
        Method::POST,
        "/api/v1/rrhh/mi-ficha/ausencias",
        Some(&reparte),
        Some(json!({ "tipo": "permiso", "desde": hasta, "hasta": hasta })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let (avisos,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notif_notificacion WHERE usuario_id = ? \
         AND evento = 'rrhh.ausencia_solicitada'",
    )
    .bind(&ids["prueba-api-rrhh-admin@amason.example"])
    .fetch_one(&pool)
    .await
    .expect("avisos");
    assert_eq!(avisos, 1);

    // --- Solo administración aprueba; después, la repartidora no puede retirarla.
    let ruta_aprobar = format!("/api/v1/rrhh/ausencias/{vacaciones}/aprobar");
    let r = pedir(&app, Method::POST, &ruta_aprobar, Some(&jefe), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(&app, Method::POST, &ruta_aprobar, Some(&admin), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(&app, Method::POST, &ruta_aprobar, Some(&admin), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("/api/v1/rrhh/mi-ficha/ausencias/{vacaciones}"),
        Some(&reparte),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Una baja médica registrada por administración se ve como «ausencia» en el calendario.
    let baja_desde = (hoy + Days::new(20)).to_string();
    let r = pedir(
        &app,
        Method::POST,
        "/api/v1/rrhh/ausencias",
        Some(&admin),
        Some(json!({
            "empleado_id": rocio,
            "tipo": "baja_medica",
            "desde": baja_desde,
            "hasta": baja_desde,
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::GET,
        &format!(
            "/api/v1/rrhh/calendario?desde={}&hasta={}",
            hoy,
            hoy + Days::new(30)
        ),
        Some(&jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let mut tipos: Vec<&str> = r.cuerpo["datos"]
        .as_array()
        .expect("datos")
        .iter()
        .filter(|a| a["empleado_id"] == rocio.as_str())
        .map(|a| a["tipo"].as_str().expect("tipo"))
        .collect();
    tipos.sort_unstable();
    assert_eq!(tipos, ["ausencia", "vacaciones"]);
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/rrhh/ausencias",
        Some(&jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::GET,
        &format!("/api/v1/rrhh/ausencias?empleado_id={rocio}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 2);
    let (avisos,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notif_notificacion WHERE usuario_id = ? \
         AND evento = 'rrhh.ausencia_resuelta'",
    )
    .bind(&cuenta_reparte)
    .fetch_one(&pool)
    .await
    .expect("avisos");
    assert_eq!(avisos, 2);

    // --- Nóminas archivadas como documentos: el mes es obligatorio y la descarga cuadra.
    let ruta_docs = format!("{EMPLEADOS}/{rocio}/documentos");
    let r = pedir_con(
        &app,
        Method::POST,
        &format!("{ruta_docs}?tipo=nomina&nombre=nomina.pdf"),
        Some(&admin),
        Body::from("%PDF ficticio"),
        Some("application/pdf"),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = pedir_con(
        &app,
        Method::POST,
        &format!("{ruta_docs}?tipo=nomina&nombre=nomina.pdf&periodo=2026-11"),
        Some(&admin),
        Body::from("%PDF ficticio"),
        Some("application/pdf"),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let documento = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = pedir(&app, Method::GET, &ruta_docs, Some(&admin), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["datos"][0]["periodo"], "2026-11");
    let r = pedir(
        &app,
        Method::GET,
        &format!("{ruta_docs}/{documento}/contenido"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.bytes, b"%PDF ficticio");
    let r = pedir(
        &app,
        Method::GET,
        &format!("{EMPLEADOS}/{manuel}/documentos/{documento}/contenido"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Baja, reactivación y eliminación (PI-98).
    let r = pedir(
        &app,
        Method::POST,
        &format!("{EMPLEADOS}/{manuel}/eliminar"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    for id in [&manuel, &rocio] {
        let r = pedir(
            &app,
            Method::DELETE,
            &format!("{EMPLEADOS}/{id}?motivo=Prueba"),
            Some(&admin),
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    }
    let r = pedir(
        &app,
        Method::POST,
        &format!("{EMPLEADOS}/{rocio}/eliminar"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::CONFLICT,
        "con documentos: {}",
        r.cuerpo
    );
    let r = pedir(
        &app,
        Method::POST,
        &format!("{EMPLEADOS}/{rocio}/reactivar"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{EMPLEADOS}/{manuel}/eliminar"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{EMPLEADOS}/{manuel}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    limpiar(&pool).await;
    let _ = std::fs::remove_dir_all(&directorio);
}
