//! Rutas de `ident` de principio a fin, contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); los usuarios de
//! prueba se borran al empezar y al terminar.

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
         WHERE u.login LIKE 'prueba-api-%@amason.example'",
        "DELETE FROM ident_rol WHERE codigo LIKE 'PRUEBA\\_API\\_%'",
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-api-%@amason.example'",
    ] {
        sqlx::query(sql).execute(pool).await.expect("limpieza");
    }
}

struct Respuesta {
    status: StatusCode,
    tipo: String,
    cookie: Option<String>,
    cuerpo: Value,
}

/// Cómo se identifica la petición.
enum Con<'a> {
    Nada,
    Cookie(&'a str),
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
        Con::Cookie(c) => peticion.header(header::COOKIE, c),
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
    let cookie = cabecera(header::SET_COOKIE);
    let bytes = to_bytes(r.into_body(), 1 << 20).await.expect("cuerpo");
    let cuerpo = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("JSON")
    };
    Respuesta {
        status,
        tipo,
        cookie,
        cuerpo,
    }
}

/// De `amason_sesion=abc; Path=...` deja `amason_sesion=abc`, como haría el navegador.
fn par_de_cookie(set_cookie: &str) -> String {
    set_cookie.split(';').next().unwrap_or_default().to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sesion_contrasena_y_altas_por_http() {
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
    registro.registrar(ModuloIdent).expect("registro");
    let activos = registro
        .resolver(&[ident::CODIGO.to_string()])
        .expect("resuelve");
    bd::migrar(&pool, &activos).await.expect("migra");
    limpiar(&pool).await;

    let root = "prueba-api-root@amason.example";
    ServicioIdent::new(pool.clone())
        .crear_primer_superadministrador(root, "Raíz de prueba", CLAVE_INICIAL)
        .await
        .expect("primer superadministrador");

    let app = api::router(EstadoApp {
        pool: pool.clone(),
        eventos: BusEventos::new(8),
        modulos: Arc::new(vec![InfoModulo {
            codigo: ident::CODIGO.into(),
            nombre: "Identidad y acceso".into(),
            version: "0.1.0".into(),
        }]),
        cookies_seguras: true,
        correo_publico: None,
        correo_interno: None,
    });
    let sesion = "/api/v1/ident/sesion";

    // --- Sin sesión: 401 con el formato de problema.
    let r = pedir(&app, Method::GET, sesion, Con::Nada, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.tipo, "application/problem+json");
    assert_eq!(r.cuerpo["codigo"], "no_autenticado");

    // --- Credenciales incorrectas y cuerpo mal formado.
    let r = pedir(
        &app,
        Method::POST,
        sesion,
        Con::Nada,
        Some(json!({ "correo": root, "contrasena": "no-es-esta" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.cuerpo["codigo"], "credenciales_no_validas");
    assert!(r.cookie.is_none());
    let r = pedir(
        &app,
        Method::POST,
        sesion,
        Con::Nada,
        Some(json!({ "correo": root })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.tipo, "application/problem+json");
    assert_eq!(r.cuerpo["codigo"], "cuerpo_no_valido");

    // --- Inicio de sesión web: cookie protegida y sin token en el cuerpo.
    let r = pedir(
        &app,
        Method::POST,
        sesion,
        Con::Nada,
        Some(json!({ "correo": " Prueba-API-Root@amason.example ", "contrasena": CLAVE_INICIAL })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["debe_cambiar_contrasena"], true);
    assert!(r.cuerpo.get("token").is_none());
    assert!(r.cuerpo["usuario"]["id"].is_string());
    let set_cookie = r.cookie.expect("cookie de sesión");
    for atributo in ["HttpOnly", "SameSite=Strict", "Secure", "Path=/api"] {
        assert!(
            set_cookie.contains(atributo),
            "falta {atributo}: {set_cookie}"
        );
    }
    // Sin «Mantener la sesión iniciada», la cookie se borra al cerrar el navegador (RF-152).
    assert!(!set_cookie.contains("Max-Age"), "{set_cookie}");
    let cookie = par_de_cookie(&set_cookie);

    let r = pedir(&app, Method::GET, sesion, Con::Cookie(&cookie), None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.cuerpo["correo"], root);
    assert_eq!(r.cuerpo["es_superadministrador"], true);
    assert_eq!(r.cuerpo["roles"][0]["rol"], "SUPERADMIN");
    // El superadministrador recibe el catálogo entero de permisos (P-07).
    let permisos = |c: &Value| -> Vec<String> {
        c["permisos"]
            .as_array()
            .expect("lista de permisos")
            .iter()
            .map(|p| p.as_str().expect("código").to_string())
            .collect()
    };
    assert!(permisos(&r.cuerpo).contains(&"ident.parametros_gestionar".to_string()));

    // --- Con la contraseña inicial sin cambiar no se puede hacer nada más.
    let alta = |correo: &str, rol: &str, departamento: &str| {
        json!({
            "correo": correo,
            "nombre_visible": "Usuario de prueba",
            "tipo": "interno",
            "rol": rol,
            "departamento": departamento,
            "contrasena_inicial": CLAVE_INICIAL,
        })
    };
    let usuarios = "/api/v1/ident/usuarios";
    let jefe = "prueba-api-jefe@amason.example";
    let r = pedir(
        &app,
        Method::POST,
        usuarios,
        Con::Cookie(&cookie),
        Some(alta(jefe, "JEFE_DEPTO", "VENT")),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);

    // --- Cambio de contraseña.
    let cambiar = "/api/v1/ident/sesion/cambiar-contrasena";
    let r = pedir(
        &app,
        Method::POST,
        cambiar,
        Con::Cookie(&cookie),
        Some(json!({ "contrasena_actual": CLAVE_INICIAL, "contrasena_nueva": "corta" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "contrasena");
    let r = pedir(
        &app,
        Method::POST,
        cambiar,
        Con::Cookie(&cookie),
        Some(json!({ "contrasena_actual": CLAVE_INICIAL, "contrasena_nueva": CLAVE_NUEVA })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);

    // --- Altas: el superadministrador crea un jefe; el jefe, solo en su departamento.
    let r = pedir(
        &app,
        Method::POST,
        usuarios,
        Con::Cookie(&cookie),
        Some(alta(jefe, "JEFE_DEPTO", "VENT")),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let jefe_id = r.cuerpo["id"].as_str().expect("id como texto").to_string();
    let r = pedir(
        &app,
        Method::POST,
        usuarios,
        Con::Cookie(&cookie),
        Some(alta(jefe, "JEFE_DEPTO", "VENT")),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::POST,
        usuarios,
        Con::Nada,
        Some(alta("prueba-api-x@amason.example", "VENTAS", "VENT")),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // El jefe entra desde la aplicación: token en el cuerpo y sin cookie.
    let r = pedir(
        &app,
        Method::POST,
        sesion,
        Con::Nada,
        Some(json!({ "correo": jefe, "contrasena": CLAVE_INICIAL, "tipo": "aplicacion" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.cookie.is_none());
    let token_jefe = r.cuerpo["token"].as_str().expect("token").to_string();
    let r = pedir(
        &app,
        Method::POST,
        cambiar,
        Con::Bearer(&token_jefe),
        Some(json!({ "contrasena_actual": CLAVE_INICIAL, "contrasena_nueva": CLAVE_NUEVA })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = pedir(
        &app,
        Method::POST,
        usuarios,
        Con::Bearer(&token_jefe),
        Some(alta("prueba-api-vendedor@amason.example", "VENTAS", "VENT")),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let vendedor_id = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = pedir(
        &app,
        Method::POST,
        usuarios,
        Con::Bearer(&token_jefe),
        Some(alta("prueba-api-compras@amason.example", "COMPRAS", "COMP")),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.cuerpo["codigo"], "prohibido");

    // --- Restablecer contraseña: el jefe no puede; el superadministrador sí; 404 si no existe.
    let restablecer = |id: &str| format!("/api/v1/ident/usuarios/{id}/restablecer-contrasena");
    let nueva = Some(json!({ "contrasena_nueva": CLAVE_NUEVA }));
    let r = pedir(
        &app,
        Method::POST,
        &restablecer(&vendedor_id),
        Con::Bearer(&token_jefe),
        nueva.clone(),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::POST,
        &restablecer(&vendedor_id),
        Con::Cookie(&cookie),
        nueva.clone(),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    for inexistente in ["0", "no-es-un-numero"] {
        let r = pedir(
            &app,
            Method::POST,
            &restablecer(inexistente),
            Con::Cookie(&cookie),
            nueva.clone(),
        )
        .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND);
    }
    assert_ne!(jefe_id, vendedor_id);

    // --- Gestión de usuarios y roles: listado, asignación con fecha de fin, baja y reactivación.
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/usuarios?buscar=prueba-api-&tam=2",
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 3);
    assert_eq!(r.cuerpo["pagina"], 1);
    assert_eq!(r.cuerpo["tam"], 2);
    assert_eq!(r.cuerpo["datos"].as_array().map(Vec::len), Some(2));
    assert!(r.cuerpo["datos"][0]["id"].is_string());
    assert!(r.cuerpo["datos"][0]["roles"].is_array());
    // El listado nunca lleva nada de la contraseña.
    assert!(!r.cuerpo.to_string().contains("argon2"));
    assert!(!r.cuerpo.to_string().contains("clave"));
    let r = pedir(&app, Method::GET, usuarios, Con::Nada, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/usuarios?tam=muchos",
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.tipo, "application/problem+json");
    assert_eq!(r.cuerpo["codigo"], "consulta_no_valida");
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/usuarios?tam=500",
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "tam");

    let roles = format!("/api/v1/ident/usuarios/{vendedor_id}/roles");
    let r = pedir(
        &app,
        Method::POST,
        &roles,
        Con::Cookie(&cookie),
        Some(json!({ "rol": "ADMINISTRATIVO", "departamento": "VENT", "hasta": "mañana" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "hasta");
    let r = pedir(
        &app,
        Method::POST,
        &roles,
        Con::Cookie(&cookie),
        Some(json!({ "rol": "ADMINISTRATIVO", "departamento": "VENT", "hasta": "2099-12-31" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let asignacion_id = r.cuerpo["id"].as_str().expect("id como texto").to_string();
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/usuarios?buscar=prueba-api-vendedor&departamento=VENT&estado=activo",
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    let ficha = &r.cuerpo["datos"][0];
    assert_eq!(ficha["id"], vendedor_id.as_str());
    assert_eq!(ficha["correo"], "prueba-api-vendedor@amason.example");
    assert_eq!(ficha["estado"], "activo");
    let temporal = ficha["roles"]
        .as_array()
        .expect("roles")
        .iter()
        .find(|rol| rol["id"] == asignacion_id.as_str())
        .expect("el rol nuevo aparece en el listado");
    assert_eq!(temporal["rol"], "ADMINISTRATIVO");
    assert_eq!(temporal["hasta"], "2099-12-31");
    let asignacion = format!("{roles}/{asignacion_id}");
    let r = pedir(
        &app,
        Method::DELETE,
        &asignacion,
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::DELETE,
        &asignacion,
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    let ficha_vendedor = format!("{usuarios}/{vendedor_id}");
    let r = pedir(
        &app,
        Method::DELETE,
        &ficha_vendedor,
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::DELETE,
        &ficha_vendedor,
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/usuarios?buscar=prueba-api-&estado=baja",
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.cuerpo["total"], 1);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha_vendedor}/reactivar"),
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::DELETE,
        "/api/v1/ident/usuarios/no-es-un-numero",
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    // El jefe no da bajas (P-13): 403 y queda en la auditoría.
    let r = pedir(
        &app,
        Method::DELETE,
        &ficha_vendedor,
        Con::Bearer(&token_jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);

    // --- Roles, catálogo de permisos y concesiones.
    let roles = "/api/v1/ident/roles";
    let r = pedir(&app, Method::GET, roles, Con::Nada, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/roles?estado=alta&tam=200",
        Con::Bearer(&token_jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let sistema = r.cuerpo["datos"]
        .as_array()
        .expect("roles")
        .iter()
        .find(|rol| rol["codigo"] == "JEFE_DEPTO")
        .expect("rol de sistema");
    assert_eq!(sistema["es_sistema"], true);
    assert_eq!(sistema["estado"], "alta");
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/roles?estado=otra",
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/departamentos",
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 6);
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/permisos?modulo=ident&tam=5&pagina=3",
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 13);
    assert_eq!(r.cuerpo["datos"].as_array().map(Vec::len), Some(3));
    assert!(r.cuerpo["datos"][0]["sensible"].is_boolean());

    // Crear un rol: el jefe no puede (P-20); el código se valida; no se repite.
    let rol_nuevo = json!({ "codigo": "PRUEBA_API_AUDITOR", "nombre": "Auditor de prueba" });
    let r = pedir(
        &app,
        Method::POST,
        roles,
        Con::Bearer(&token_jefe),
        Some(rol_nuevo.clone()),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::POST,
        roles,
        Con::Cookie(&cookie),
        Some(json!({ "codigo": "con espacios", "nombre": "Auditor de prueba" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "codigo");
    let r = pedir(
        &app,
        Method::POST,
        roles,
        Con::Cookie(&cookie),
        Some(rol_nuevo.clone()),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["id"], "PRUEBA_API_AUDITOR");
    let r = pedir(
        &app,
        Method::POST,
        roles,
        Con::Cookie(&cookie),
        Some(rol_nuevo),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);

    // Modificar: el rol nuevo sí; uno de sistema, no.
    let rol = "/api/v1/ident/roles/PRUEBA_API_AUDITOR";
    let r = pedir(
        &app,
        Method::PATCH,
        rol,
        Con::Cookie(&cookie),
        Some(json!({ "descripcion": "Rol ficticio de las pruebas" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::PATCH,
        "/api/v1/ident/roles/VENTAS",
        Con::Cookie(&cookie),
        Some(json!({ "nombre": "Otro nombre" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::PATCH,
        "/api/v1/ident/roles/PRUEBA_API_NO_EXISTE",
        Con::Cookie(&cookie),
        Some(json!({ "nombre": "Otro nombre" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // Conceder y retirar permisos (P-04, P-05, P-07).
    let permisos_del_rol = format!("{rol}/permisos");
    let ver_usuarios = json!({ "permiso": "ident.usuarios_ver", "ambito": "todos" });
    let r = pedir(
        &app,
        Method::POST,
        &permisos_del_rol,
        Con::Bearer(&token_jefe),
        Some(ver_usuarios.clone()),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::POST,
        &permisos_del_rol,
        Con::Cookie(&cookie),
        Some(json!({ "permiso": "ident.usuarios_ver", "ambito": "universal" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::POST,
        &permisos_del_rol,
        Con::Cookie(&cookie),
        Some(json!({ "permiso": "ident.no_existe", "ambito": "todos" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "permiso");
    let r = pedir(
        &app,
        Method::POST,
        "/api/v1/ident/roles/JEFE_DEPTO/permisos",
        Con::Cookie(&cookie),
        Some(
            json!({ "permiso": "ident.auditoria_ver", "departamento": "VENT", "ambito": "todos" }),
        ),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "ambito");
    let r = pedir(
        &app,
        Method::POST,
        "/api/v1/ident/roles/SUPERADMIN/permisos",
        Con::Cookie(&cookie),
        Some(ver_usuarios.clone()),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "rol");
    let r = pedir(
        &app,
        Method::POST,
        &permisos_del_rol,
        Con::Cookie(&cookie),
        Some(ver_usuarios.clone()),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let concesion_id = r.cuerpo["id"].as_str().expect("id como texto").to_string();
    let r = pedir(
        &app,
        Method::POST,
        &permisos_del_rol,
        Con::Cookie(&cookie),
        Some(ver_usuarios),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::GET,
        &permisos_del_rol,
        Con::Bearer(&token_jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    let concedido = &r.cuerpo["datos"][0];
    assert_eq!(concedido["id"], concesion_id.as_str());
    assert_eq!(concedido["permiso"], "ident.usuarios_ver");
    assert_eq!(concedido["ambito"], "todos");
    assert_eq!(concedido["sensible"], false);
    assert!(concedido.get("departamento").is_none());
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/roles/PRUEBA_API_NO_EXISTE/permisos",
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let concesion = format!("{permisos_del_rol}/{concesion_id}");
    let r = pedir(
        &app,
        Method::DELETE,
        &concesion,
        Con::Bearer(&token_jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = pedir(&app, Method::DELETE, &concesion, Con::Cookie(&cookie), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(&app, Method::DELETE, &concesion, Con::Cookie(&cookie), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("{permisos_del_rol}/no-es-un-numero"),
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // Baja y reactivación del rol; los de sistema no se dan de baja.
    let r = pedir(&app, Method::DELETE, rol, Con::Bearer(&token_jefe), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = pedir(&app, Method::DELETE, rol, Con::Cookie(&cookie), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(&app, Method::DELETE, rol, Con::Cookie(&cookie), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/roles?estado=baja",
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert!(
        r.cuerpo["datos"]
            .as_array()
            .expect("roles")
            .iter()
            .any(|x| x["codigo"] == "PRUEBA_API_AUDITOR"
                && x["descripcion"] == "Rol ficticio de las pruebas")
    );
    let r = pedir(
        &app,
        Method::POST,
        &format!("{rol}/reactivar"),
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::DELETE,
        "/api/v1/ident/roles/VENTAS",
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);

    // --- Auditoría: solo administración la ve (P-11, cambiada el 21 dic 2026).
    let auditoria = "/api/v1/ident/auditoria";
    let r = pedir(&app, Method::GET, auditoria, Con::Nada, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/auditoria?modulo=ident&entidad=ident_rol&resultado=ok&tam=3",
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["tam"], 3);
    assert_eq!(r.cuerpo["datos"].as_array().map(Vec::len), Some(3));
    let apunte = &r.cuerpo["datos"][0];
    assert!(apunte["id"].is_string());
    assert!(apunte["momento"].as_str().is_some_and(|m| m.ends_with('Z')));
    assert_eq!(apunte["entidad"], "ident_rol");
    assert_eq!(apunte["resultado"], "ok");
    assert_eq!(apunte["usuario"]["correo"], root);
    assert!(apunte["valores_despues"].is_object());
    for (consulta, campo) in [
        ("accion=inventada", "accion"),
        ("resultado=regular", "resultado"),
        ("desde=ayer", "desde"),
        ("usuario=alguien", "usuario"),
        ("desde=2026-12-31&hasta=2026-12-01", "hasta"),
    ] {
        let r = pedir(
            &app,
            Method::GET,
            &format!("{auditoria}?{consulta}"),
            Con::Cookie(&cookie),
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{consulta}");
        assert_eq!(r.cuerpo["campo"], campo, "{consulta}");
    }
    // P-11 cambiada en la hoja del cliente (21 dic 2026): el jefe ya no ve la auditoría, ni la de
    // su propio departamento.
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/auditoria?departamento=VENT&accion=alta&desde=2026-01-01",
        Con::Bearer(&token_jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let antes: chrono::NaiveDateTime = sqlx::query_scalar("SELECT UTC_TIMESTAMP(3)")
        .fetch_one(&pool)
        .await
        .expect("hora de la BD");
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/auditoria?departamento=COMP",
        Con::Bearer(&token_jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    // El módulo ya apunta este intento; la capa de lecturas denegadas no lo repite.
    let entidades: Vec<String> = sqlx::query_scalar(
        "SELECT entidad FROM nucleo_auditoria WHERE resultado = 'denegado' \
         AND entidad IN ('nucleo_auditoria', '/ident/auditoria') AND valores_despues LIKE '%COMP%' \
         AND momento >= ?",
    )
    .bind(antes)
    .fetch_all(&pool)
    .await
    .expect("apuntes");
    assert_eq!(entidades, ["nucleo_auditoria"]);

    // --- Modificar y eliminar usuarios: correo y nombre; eliminar exige la baja previa (P-08).
    let r = pedir(
        &app,
        Method::POST,
        usuarios,
        Con::Cookie(&cookie),
        Some(alta(
            "prueba-api-temporal@amason.example",
            "COMPRAS",
            "COMP",
        )),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let temporal = format!(
        "{usuarios}/{}",
        r.cuerpo["id"].as_str().expect("id como texto")
    );
    let r = pedir(
        &app,
        Method::PATCH,
        &temporal,
        Con::Cookie(&cookie),
        Some(json!({ "correo": "Prueba-API-Temp@amason.example", "nombre_visible": "Temporal" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{usuarios}?buscar=prueba-api-temp@"),
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.cuerpo["total"], 1, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["datos"][0]["nombre_visible"], "Temporal");
    let r = pedir(
        &app,
        Method::PATCH,
        &temporal,
        Con::Cookie(&cookie),
        Some(json!({ "correo": "sin-arroba" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "correo");
    let r = pedir(
        &app,
        Method::PATCH,
        &temporal,
        Con::Cookie(&cookie),
        Some(json!({ "correo": jefe })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    // El jefe de ventas no toca a alguien de compras, ni elimina a nadie.
    let r = pedir(
        &app,
        Method::PATCH,
        &temporal,
        Con::Bearer(&token_jefe),
        Some(json!({ "nombre_visible": "Otro" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let eliminar = format!("{temporal}/eliminar");
    let r = pedir(
        &app,
        Method::POST,
        &eliminar,
        Con::Bearer(&token_jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(&app, Method::POST, &eliminar, Con::Cookie(&cookie), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = pedir(&app, Method::DELETE, &temporal, Con::Cookie(&cookie), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = pedir(&app, Method::POST, &eliminar, Con::Cookie(&cookie), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(&app, Method::POST, &eliminar, Con::Cookie(&cookie), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{usuarios}/abc/eliminar"),
        Con::Cookie(&cookie),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Parámetros del sistema: solo el superadministrador (P-07).
    let parametros = "/api/v1/ident/parametros";
    let retencion = format!("{parametros}/auditoria.retencion_dias");
    let r = pedir(
        &app,
        Method::GET,
        parametros,
        Con::Bearer(&token_jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(&app, Method::GET, parametros, Con::Cookie(&cookie), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let inicial = r.cuerpo["datos"]
        .as_array()
        .and_then(|d| d.iter().find(|p| p["clave"] == "auditoria.retencion_dias"))
        .and_then(|p| p["valor"].as_str())
        .expect("parámetro sembrado")
        .to_string();
    let r = pedir(
        &app,
        Method::PATCH,
        &retencion,
        Con::Bearer(&token_jefe),
        Some(json!({ "valor": "30" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::PATCH,
        &retencion,
        Con::Cookie(&cookie),
        Some(json!({ "valor": "mucho" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "valor");
    let r = pedir(
        &app,
        Method::PATCH,
        &retencion,
        Con::Cookie(&cookie),
        Some(json!({ "valor": "400" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["valor"], "400");
    assert_eq!(r.cuerpo["tipo"], "entero");
    assert!(r.cuerpo["actualizado_en"].is_string());
    let r = pedir(
        &app,
        Method::PATCH,
        &retencion,
        Con::Cookie(&cookie),
        Some(json!({ "valor": inicial })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = pedir(
        &app,
        Method::PATCH,
        &format!("{parametros}/no.existe"),
        Con::Cookie(&cookie),
        Some(json!({ "valor": "1" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Renovación del token de la aplicación; el viejo deja de valer y delata la reutilización.
    let renovar = "/api/v1/ident/sesion/renovar";
    let r = pedir(&app, Method::POST, renovar, Con::Bearer(&token_jefe), None).await;
    assert_eq!(r.status, StatusCode::OK);
    let token_nuevo = r.cuerpo["token"].as_str().expect("token").to_string();
    assert_ne!(token_nuevo, token_jefe);
    let r = pedir(&app, Method::GET, sesion, Con::Bearer(&token_nuevo), None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.cuerpo["roles"][0]["departamento"], "VENT");
    // El jefe recibe sus permisos vigentes: asigna roles, pero no gestiona permisos (P-04, P-12).
    let suyos = permisos(&r.cuerpo);
    assert!(
        suyos.contains(&"ident.roles_asignar".to_string()),
        "{suyos:?}"
    );
    assert!(
        !suyos.contains(&"ident.permisos_gestionar".to_string()),
        "{suyos:?}"
    );
    let r = pedir(&app, Method::POST, renovar, Con::Bearer(&token_jefe), None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = pedir(&app, Method::GET, sesion, Con::Bearer(&token_nuevo), None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    // La cookie de una sesión web no se puede renovar.
    let r = pedir(&app, Method::POST, renovar, Con::Cookie(&cookie), None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // --- Cierre de sesión: borra la cookie y la sesión deja de valer.
    let r = pedir(&app, Method::DELETE, sesion, Con::Cookie(&cookie), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert!(r.cookie.expect("borrado de cookie").contains("Max-Age=0"));
    let r = pedir(&app, Method::GET, sesion, Con::Cookie(&cookie), None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = pedir(&app, Method::DELETE, sesion, Con::Nada, None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);

    limpiar(&pool).await;
}
