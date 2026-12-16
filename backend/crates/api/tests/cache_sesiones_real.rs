//! Memoria de sesiones y permisos (`ident::cache`) encendida, como en el servidor, contra una
//! MariaDB real: lo recordado nunca retrasa un cierre de sesión, una renovación ni un cambio de
//! permisos (P-21, RNF-05). También comprueba que el inicio de sesión ya trae roles y permisos.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Va en su propio fichero porque la memoria es
//! del proceso. Datos ficticios (RF-06); se borran al empezar y al terminar.

use std::sync::Arc;

use api::estado::{EstadoApp, InfoModulo};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use ident::ModuloIdent;
use ident::permisos::{Ambito, RolAsignado, Sujeto};
use ident::roles::{NuevaConcesion, NuevoRol};
use ident::servicio::ServicioIdent;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::eventos::BusEventos;
use nucleo::registro::RegistroModulos;
use serde_json::{Value, json};
use sqlx::MySqlPool;
use tower::ServiceExt;

const CLAVE: &str = "clave-inicial-de-prueba";
const ROOT: &str = "prueba-cache-root@amason.example";
const ROL: &str = "PRUEBA_CACHE_ROL";
const PERMISO: &str = "ident.usuarios_ver";

async fn limpiar(pool: &MySqlPool) {
    for sql in [
        "DELETE rp FROM ident_rol_permiso rp JOIN ident_rol r ON r.id = rp.rol_id \
         WHERE r.codigo = 'PRUEBA_CACHE_ROL'",
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login LIKE 'prueba-cache-%@amason.example'",
        "DELETE FROM ident_rol WHERE codigo = 'PRUEBA_CACHE_ROL'",
        "DELETE s FROM ident_sesion s JOIN ident_usuario u ON u.id = s.usuario_id \
         WHERE u.login LIKE 'prueba-cache-%@amason.example'",
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-cache-%@amason.example'",
    ] {
        sqlx::query(sql).execute(pool).await.expect("limpieza");
    }
}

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
) -> (StatusCode, Option<String>, Value) {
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
    let cookie = r
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .map(|c| c.split(';').next().unwrap_or_default().to_string());
    let bytes = to_bytes(r.into_body(), 1 << 20).await.expect("cuerpo");
    let cuerpo = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("JSON")
    };
    (status, cookie, cuerpo)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lo_recordado_no_retrasa_cierres_renovaciones_ni_permisos() {
    let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") else {
        eprintln!("AMASON_BD_URL_PRUEBAS no definida: prueba omitida");
        return;
    };
    let pool = bd::crear_pool(&ConfigBd {
        url,
        max_conexiones: 4,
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
    let root_id = ServicioIdent::new(pool.clone())
        .crear_primer_superadministrador(ROOT, "Raíz de prueba", CLAVE)
        .await
        .expect("primer superadministrador");

    // Como el servidor al arrancar.
    ident::cache::activar(pool.clone());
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
    let entrar = |tipo: &str| json!({ "correo": ROOT, "contrasena": CLAVE, "tipo": tipo });

    // --- El inicio de sesión trae ya quién es y sus permisos (no hace falta otro GET).
    let (status, cookie, cuerpo) =
        pedir(&app, Method::POST, sesion, Con::Nada, Some(entrar("web"))).await;
    assert_eq!(status, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["sesion"]["correo"], ROOT);
    assert_eq!(cuerpo["sesion"]["es_superadministrador"], true);
    assert!(
        cuerpo["sesion"]["permisos"]
            .as_array()
            .is_some_and(|p| p.iter().any(|x| x == PERMISO)),
        "{cuerpo}"
    );
    let cookie = cookie.expect("cookie");

    // --- Recordada: responde igual varias veces; al cerrarla deja de valer al momento.
    for _ in 0..3 {
        let (status, _, cuerpo) =
            pedir(&app, Method::GET, sesion, Con::Cookie(&cookie), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(cuerpo["correo"], ROOT);
    }
    let (status, _, _) = pedir(&app, Method::DELETE, sesion, Con::Cookie(&cookie), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = pedir(&app, Method::GET, sesion, Con::Cookie(&cookie), None).await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "sesión cerrada pero recordada"
    );

    // --- Token de la aplicación: tras renovarlo, el viejo no vale aunque estuviera recordado.
    let (status, _, cuerpo) = pedir(
        &app,
        Method::POST,
        sesion,
        Con::Nada,
        Some(entrar("aplicacion")),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let viejo = cuerpo["token"].as_str().expect("token").to_string();
    let (status, _, _) = pedir(&app, Method::GET, sesion, Con::Bearer(&viejo), None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, cuerpo) = pedir(
        &app,
        Method::POST,
        "/api/v1/ident/sesion/renovar",
        Con::Bearer(&viejo),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(cuerpo.get("sesion").is_none(), "al renovar no se envía");
    let nuevo = cuerpo["token"].as_str().expect("token").to_string();
    let (status, _, _) = pedir(&app, Method::GET, sesion, Con::Bearer(&nuevo), None).await;
    assert_eq!(status, StatusCode::OK);
    // Usar el viejo delata un robo: se revoca la sesión entera, también el token nuevo recordado.
    let (status, _, _) = pedir(&app, Method::GET, sesion, Con::Bearer(&viejo), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _, _) = pedir(&app, Method::GET, sesion, Con::Bearer(&nuevo), None).await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "sesión revocada pero recordada"
    );

    // --- Matriz de permisos recordada: conceder y retirar valen al instante (P-21).
    let servicio = ServicioIdent::new(pool.clone());
    let actor = Sujeto {
        usuario_id: root_id,
        activo: true,
        roles: vec![RolAsignado::new(ident::permisos::ROL_SUPERADMIN, None)],
    };
    servicio
        .crear_rol(
            &actor,
            &NuevoRol {
                codigo: ROL,
                nombre: "Rol de prueba de la memoria",
                descripcion: None,
            },
        )
        .await
        .expect("crea el rol");
    let con_rol = Sujeto {
        usuario_id: root_id,
        activo: true,
        roles: vec![RolAsignado::new(ROL, None)],
    };
    let puede = || async {
        let mut conexion = pool.acquire().await.expect("conexión");
        ident::interfaz::matriz_vigente(&mut conexion)
            .await
            .expect("matriz")
            .puede(&con_rol, PERMISO, None)
    };
    assert!(!puede().await);
    assert!(!puede().await, "recordada, sigue sin el permiso");
    let id = servicio
        .conceder_permiso(
            &actor,
            ROL,
            &NuevaConcesion {
                permiso: PERMISO,
                departamento: None,
                ambito: Ambito::Todos,
            },
        )
        .await
        .expect("concede");
    assert!(puede().await, "concedido pero no se ve al instante");
    assert!(puede().await);
    servicio
        .retirar_permiso(&actor, ROL, id)
        .await
        .expect("retira");
    assert!(!puede().await, "retirado pero se sigue viendo");

    ident::cache::desactivar();
    limpiar(&pool).await;
}
