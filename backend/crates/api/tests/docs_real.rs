//! Rutas de `docs` de principio a fin, contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); los usuarios, las
//! carpetas y los documentos de prueba se borran al empezar y al terminar, y los ficheros van a
//! un directorio temporal.

use std::sync::Arc;

use api::estado::{EstadoApp, InfoModulo};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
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
const PREFIJO: &str = "Prueba docs";

async fn limpiar(pool: &MySqlPool) {
    // Documentos de las carpetas de prueba (versiones y vínculos caen en cascada) y, después, las
    // carpetas, de las más nuevas a las más antiguas para no tropezar con las subcarpetas.
    sqlx::query(
        "DELETE d FROM docs_documento d JOIN docs_carpeta c ON c.id = d.carpeta_id \
         WHERE c.nombre LIKE 'Prueba docs%' OR c.carpeta_padre_id IN \
         (SELECT id FROM (SELECT id FROM docs_carpeta WHERE nombre LIKE 'Prueba docs%') x)",
    )
    .execute(pool)
    .await
    .expect("limpieza de documentos");
    loop {
        let r = sqlx::query(
            "DELETE FROM docs_carpeta WHERE id IN (SELECT id FROM (SELECT c.id FROM docs_carpeta c \
             LEFT JOIN docs_carpeta h ON h.carpeta_padre_id = c.id \
             WHERE h.id IS NULL AND (c.nombre LIKE 'Prueba docs%' OR c.carpeta_padre_id IN \
             (SELECT id FROM docs_carpeta WHERE nombre LIKE 'Prueba docs%'))) x)",
        )
        .execute(pool)
        .await
        .expect("limpieza de carpetas");
        if r.rows_affected() == 0 {
            break;
        }
    }
    for sql in [
        "DELETE p FROM docs_privilegio p JOIN ident_usuario u ON u.id = p.usuario_id \
         WHERE u.login LIKE 'prueba-docs-%@amason.example'",
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login LIKE 'prueba-docs-%@amason.example'",
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-docs-%@amason.example'",
    ] {
        sqlx::query(sql)
            .execute(pool)
            .await
            .expect("limpieza de usuarios");
    }
}

struct Respuesta {
    status: StatusCode,
    cabeceras: HeaderMap,
    bytes: Vec<u8>,
}

impl Respuesta {
    fn json(&self) -> Value {
        if self.bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&self.bytes).expect("JSON")
        }
    }

    fn cabecera(&self, nombre: header::HeaderName) -> String {
        self.cabeceras
            .get(nombre)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string()
    }
}

/// Petición con un cuerpo cualquiera (JSON o fichero) y, si se da, un token.
async fn enviar(
    app: &Router,
    metodo: Method,
    ruta: &str,
    token: Option<&str>,
    cuerpo: Option<(&str, Vec<u8>)>,
) -> Respuesta {
    let mut peticion = Request::builder().method(metodo).uri(ruta);
    if let Some(t) = token {
        peticion = peticion.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let peticion = match cuerpo {
        Some((tipo, datos)) => peticion
            .header(header::CONTENT_TYPE, tipo)
            .body(Body::from(datos)),
        None => peticion.body(Body::empty()),
    }
    .expect("petición");
    let r = app.clone().oneshot(peticion).await.expect("respuesta");
    let status = r.status();
    let cabeceras = r.headers().clone();
    let bytes = to_bytes(r.into_body(), 1 << 22)
        .await
        .expect("cuerpo")
        .to_vec();
    Respuesta {
        status,
        cabeceras,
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
    let cuerpo = cuerpo.map(|v| ("application/json", v.to_string().into_bytes()));
    enviar(app, metodo, ruta, token, cuerpo).await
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
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    let token = r.json()["token"].as_str().expect("token").to_string();
    let r = pedir(
        app,
        Method::POST,
        "/api/v1/ident/sesion/cambiar-contrasena",
        Some(&token),
        Some(json!({ "contrasena_actual": CLAVE_INICIAL, "contrasena_nueva": CLAVE_NUEVA })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.json());
    token
}

fn id(r: &Respuesta) -> String {
    r.json()["id"].as_str().expect("id como texto").to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gestion_documental_por_http() {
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
    let codigos = ["ident", "docs"];
    let activos = registro
        .resolver(&codigos.map(str::to_string))
        .expect("resuelve");
    bd::migrar(&pool, &activos).await.expect("migra");
    limpiar(&pool).await;

    let directorio = std::env::temp_dir().join(format!("amason-docs-api-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directorio);
    api::docs::fijar_almacen(docs::almacen::Almacen::new(&directorio));

    let root = "prueba-docs-root@amason.example";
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
    let carpetas = "/api/v1/docs/carpetas";
    let documentos = "/api/v1/docs/documentos";

    // --- Sin sesión, 401; con el módulo inactivo, la ruta no existe (ADR-0005).
    let r = pedir(&app, Method::GET, carpetas, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.cabecera(header::CONTENT_TYPE), "application/problem+json");
    let solo_ident = api::router(estado(&["ident"]));
    let r = pedir(&solo_ident, Method::GET, carpetas, None, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- El superadministrador crea un vendedor, un comprador y un jefe de compras.
    let token_root = entrar(&app, root).await;
    for (correo, rol, departamento) in [
        ("prueba-docs-vende@amason.example", "VENTAS", "VENT"),
        ("prueba-docs-compra@amason.example", "COMPRAS", "COMP"),
        ("prueba-docs-jefe@amason.example", "JEFE_DEPTO", "COMP"),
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
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.json());
    }
    let vendedor = entrar(&app, "prueba-docs-vende@amason.example").await;
    let comprador = entrar(&app, "prueba-docs-compra@amason.example").await;
    let jefe = entrar(&app, "prueba-docs-jefe@amason.example").await;

    // --- Carpetas raíz: solo las crea la administración (RF-149); sin departamento, 422.
    let raiz = format!("{PREFIJO} contratos");
    let r = pedir(
        &app,
        Method::POST,
        carpetas,
        Some(&vendedor),
        Some(json!({ "nombre": format!("{PREFIJO} propia"), "departamento": "VENT" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.json()["codigo"], "prohibido");
    let r = pedir(
        &app,
        Method::POST,
        carpetas,
        Some(&token_root),
        Some(json!({ "nombre": format!("{PREFIJO} sin dueño") })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.json()["campo"], "departamento");
    let r = pedir(
        &app,
        Method::POST,
        carpetas,
        Some(&token_root),
        Some(json!({ "nombre": raiz, "departamento": "VENT" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json());
    let carpeta = id(&r);
    let r = pedir(
        &app,
        Method::POST,
        carpetas,
        Some(&token_root),
        Some(json!({ "nombre": raiz, "departamento": "VENT" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);

    // --- Una carpeta nueva no la ve nadie más que la administración (RF-149): para el
    //     vendedor no existe, aunque sea de su departamento.
    let r = pedir(
        &app,
        Method::GET,
        &format!("{carpetas}/{carpeta}"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Privilegios: ventas la gestiona; el jefe de compras, en persona, solo lee.
    let privilegios = format!("{carpetas}/{carpeta}/privilegios");
    let r = pedir(
        &app,
        Method::PUT,
        &privilegios,
        Some(&token_root),
        Some(json!({ "rol": "VENTAS", "departamento": "VENT", "nivel": "gestionar" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    let (id_jefe,): (u64,) = sqlx::query_as(
        "SELECT id FROM ident_usuario WHERE login = 'prueba-docs-jefe@amason.example'",
    )
    .fetch_one(&pool)
    .await
    .expect("jefe");
    let (id_comprador,): (u64,) = sqlx::query_as(
        "SELECT id FROM ident_usuario WHERE login = 'prueba-docs-compra@amason.example'",
    )
    .fetch_one(&pool)
    .await
    .expect("comprador");
    let r = pedir(
        &app,
        Method::PUT,
        &privilegios,
        Some(&token_root),
        Some(json!({ "usuario_id": id_jefe.to_string(), "nivel": "leer" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    // Ni los dos a la vez ni un rol que no existe.
    let r = pedir(
        &app,
        Method::PUT,
        &privilegios,
        Some(&token_root),
        Some(json!({ "usuario_id": "1", "rol": "VENTAS", "nivel": "leer" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = pedir(
        &app,
        Method::PUT,
        &privilegios,
        Some(&token_root),
        Some(json!({ "rol": "NO_EXISTE", "nivel": "leer" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.json()["campo"], "rol");
    // El que solo lee no ve ni toca los privilegios; para el comprador, la carpeta no existe.
    let r = pedir(&app, Method::GET, &privilegios, Some(&jefe), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(&app, Method::GET, &privilegios, Some(&comprador), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = pedir(&app, Method::GET, &privilegios, Some(&vendedor), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    let lista = r.json();
    assert_eq!(lista["propios"].as_array().map(Vec::len), Some(2));
    assert!(lista["heredados"].as_array().is_some_and(Vec::is_empty));

    // Subcarpeta: hereda el departamento y los privilegios.
    let r = pedir(
        &app,
        Method::POST,
        carpetas,
        Some(&vendedor),
        Some(json!({ "nombre": "2026", "carpeta_padre_id": carpeta })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json());
    let subcarpeta = id(&r);
    let r = pedir(
        &app,
        Method::POST,
        carpetas,
        Some(&jefe),
        Some(json!({ "nombre": "del jefe", "carpeta_padre_id": carpeta })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "solo lee");
    let r = pedir(
        &app,
        Method::GET,
        &format!("{carpetas}/{subcarpeta}"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    let ficha = r.json();
    assert_eq!(ficha["departamento"], "VENT");
    assert_eq!(ficha["nivel"], "gestionar");
    assert_eq!(ficha["ruta"].as_array().map(Vec::len), Some(2));
    let r = pedir(
        &app,
        Method::GET,
        &format!("{carpetas}/{subcarpeta}/privilegios"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.json()["heredados"].as_array().map(Vec::len), Some(2));
    // Las raíces de ventas las ven el vendedor y el jefe de compras, pero no el comprador.
    let r = pedir(&app, Method::GET, carpetas, Some(&comprador), None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(
        !r.json()
            .as_array()
            .expect("lista")
            .iter()
            .any(|c| c["id"] == carpeta.as_str())
    );
    let r = pedir(&app, Method::GET, carpetas, Some(&jefe), None).await;
    let raiz_del_jefe = r
        .json()
        .as_array()
        .expect("lista")
        .iter()
        .find(|c| c["id"] == carpeta.as_str())
        .cloned()
        .expect("la ve");
    assert_eq!(raiz_del_jefe["nivel"], "leer");

    // --- La asignación más cercana manda: al comprador se le da lectura solo en la
    //     subcarpeta; la ve como primer nivel y su ruta empieza en ella.
    let r = pedir(
        &app,
        Method::PUT,
        &format!("{carpetas}/{subcarpeta}/privilegios"),
        Some(&vendedor),
        Some(json!({ "usuario_id": id_comprador.to_string(), "nivel": "leer" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    let privilegio_comprador = id(&r);
    let r = pedir(&app, Method::GET, carpetas, Some(&comprador), None).await;
    assert!(
        r.json()
            .as_array()
            .expect("lista")
            .iter()
            .any(|c| c["id"] == subcarpeta.as_str())
    );
    let r = pedir(
        &app,
        Method::GET,
        &format!("{carpetas}/{subcarpeta}"),
        Some(&comprador),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    assert_eq!(r.json()["ruta"].as_array().map(Vec::len), Some(1));
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("{carpetas}/{subcarpeta}/privilegios/{privilegio_comprador}"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{carpetas}/{subcarpeta}"),
        Some(&comprador),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "al instante (P-21)");
    // Y «oculto» corta la herencia: el jefe deja de ver la subcarpeta.
    let r = pedir(
        &app,
        Method::PUT,
        &format!("{carpetas}/{subcarpeta}/privilegios"),
        Some(&vendedor),
        Some(json!({ "usuario_id": id_jefe.to_string(), "nivel": "oculto" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let privilegio_oculto = id(&r);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{carpetas}/{subcarpeta}"),
        Some(&jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("{carpetas}/{subcarpeta}/privilegios/{privilegio_oculto}"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let (apuntes,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE modulo = 'docs' \
         AND entidad = 'docs_privilegio'",
    )
    .fetch_one(&pool)
    .await
    .expect("auditoría");
    assert!(apuntes >= 6, "cada concesión y retirada queda apuntada");

    // --- Subida: 201; vacío, 422; carpeta no numérica, 422; nombre repetido, 409.
    let subir = |token: String, ruta: String, tipo: &'static str, datos: &'static [u8]| {
        let app = app.clone();
        async move {
            enviar(
                &app,
                Method::POST,
                &ruta,
                Some(&token),
                Some((tipo, datos.to_vec())),
            )
            .await
        }
    };
    let ruta_subida = format!(
        "{documentos}?carpeta_id={carpeta}&nombre=Contrato%20a%C3%B1o.txt&propiedades=%7B%22anio%22%3A2026%7D&comentario=primera"
    );
    let r = subir(vendedor.clone(), ruta_subida.clone(), "text/plain", b"hola").await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json());
    let doc = id(&r);
    let r = subir(vendedor.clone(), ruta_subida.clone(), "text/plain", b"otra").await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = subir(
        vendedor.clone(),
        format!("{documentos}?carpeta_id={carpeta}&nombre=vacio.txt"),
        "text/plain",
        b"",
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.json()["campo"], "contenido");
    let r = subir(
        vendedor.clone(),
        format!("{documentos}?carpeta_id=abc&nombre=x.txt"),
        "text/plain",
        b"x",
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = subir(
        comprador.clone(),
        format!("{documentos}?carpeta_id={carpeta}&nombre=intruso.txt"),
        "text/plain",
        b"x",
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "para él no existe"
    );
    let r = subir(
        jefe.clone(),
        format!("{documentos}?carpeta_id={carpeta}&nombre=intruso.txt"),
        "text/plain",
        b"x",
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "solo lee");

    // --- Consulta: el comprador no la ve; el jefe de compras sí, pero no modifica.
    let ficha_doc = format!("{documentos}/{doc}");
    let r = pedir(&app, Method::GET, &ficha_doc, Some(&comprador), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = pedir(&app, Method::GET, &ficha_doc, Some(&jefe), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    let f = r.json();
    assert_eq!(f["nombre"], "Contrato año.txt");
    assert_eq!(f["tipo_mime"], "text/plain");
    assert_eq!(f["propiedades"]["anio"], 2026);
    assert_eq!(f["versiones"][0]["comentario"], "primera");
    // El documento trae el nivel de quien consulta en su carpeta, para los botones de la pantalla.
    assert_eq!(f["nivel"], "leer");
    let r = pedir(
        &app,
        Method::PATCH,
        &ficha_doc,
        Some(&jefe),
        Some(json!({ "nombre": "otro.txt" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{documentos}/abc"),
        Some(&jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{documentos}/999999999"),
        Some(&jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Versiones y descarga: la nueva es la actual; la anterior sigue disponible.
    let r = enviar(
        &app,
        Method::POST,
        &format!("{ficha_doc}/versiones?comentario=segunda"),
        Some(&vendedor),
        Some(("text/plain; charset=utf-8", b"hola v2".to_vec())),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json());
    assert_eq!(r.json()["numero"], 2);
    let r = enviar(
        &app,
        Method::GET,
        &format!("{ficha_doc}/contenido"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.bytes, b"hola v2");
    assert_eq!(r.cabecera(header::CONTENT_TYPE), "text/plain");
    assert!(
        r.cabecera(header::CONTENT_DISPOSITION)
            .contains("filename*=UTF-8''Contrato%20a%C3%B1o.txt")
    );
    let r = enviar(
        &app,
        Method::GET,
        &format!("{ficha_doc}/contenido?version=1"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.bytes, b"hola");
    let r = enviar(
        &app,
        Method::GET,
        &format!("{ficha_doc}/contenido?version=9"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Vínculos y búsqueda (RF-102, RF-103).
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha_doc}/vinculos"),
        Some(&vendedor),
        Some(json!({ "entidad": "terceros_cliente", "entidad_id": "424242" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json());
    let vinculo = id(&r);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha_doc}/vinculos"),
        Some(&vendedor),
        Some(json!({ "entidad": "terceros_cliente", "entidad_id": "424242" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha_doc}/vinculos"),
        Some(&vendedor),
        Some(json!({ "entidad": "Clientes", "entidad_id": "1" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    for consulta in [
        "entidad=terceros_cliente&entidad_id=424242".to_string(),
        "propiedad=anio&valor=2026".to_string(),
        "propiedad=anio".to_string(),
        format!("carpeta_id={carpeta}&buscar=a%C3%B1o&tipo_mime=text/"),
    ] {
        let r = pedir(
            &app,
            Method::GET,
            &format!("{documentos}?{consulta}"),
            Some(&vendedor),
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{consulta}: {}", r.json());
        assert_eq!(r.json()["total"], 1, "{consulta}");
        assert_eq!(r.json()["datos"][0]["id"], doc.as_str(), "{consulta}");
        assert_eq!(r.json()["datos"][0]["version_actual"], 2);
    }
    let r = pedir(
        &app,
        Method::GET,
        &format!("{documentos}?entidad=terceros_cliente&entidad_id=424242"),
        Some(&comprador),
        None,
    )
    .await;
    assert_eq!(r.json()["total"], 0, "compras no ve los de ventas");
    let r = pedir(
        &app,
        Method::GET,
        &format!("{documentos}?tam=0"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("{ficha_doc}/vinculos/{vinculo}"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);

    // --- Sensibles: el jefe de compras no los ve, ni en la lista ni en la ficha.
    let r = subir(
        vendedor.clone(),
        format!("{documentos}?carpeta_id={subcarpeta}&nombre=nomina.pdf&sensible=true"),
        "application/pdf",
        b"%PDF-ficticio",
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json());
    let sensible = id(&r);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{documentos}?carpeta_id={subcarpeta}"),
        Some(&jefe),
        None,
    )
    .await;
    assert_eq!(r.json()["total"], 0);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{documentos}/{sensible}"),
        Some(&jefe),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{documentos}/{sensible}"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);

    // --- Mover y renombrar dentro del departamento.
    let r = pedir(
        &app,
        Method::PATCH,
        &ficha_doc,
        Some(&vendedor),
        Some(json!({ "nombre": "Contrato firmado.txt", "carpeta_id": subcarpeta, "propiedades": {} })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.json());
    let r = pedir(
        &app,
        Method::PATCH,
        &ficha_doc,
        Some(&vendedor),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);

    // --- Papelera: la carpeta con contenido no va; el documento sí y vuelve; eliminar
    //     definitivamente solo quien puede (P-08) y solo desde la papelera.
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("{carpetas}/{subcarpeta}"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha_doc}/eliminar"),
        Some(&token_root),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "solo desde la papelera");
    let r = pedir(&app, Method::DELETE, &ficha_doc, Some(&vendedor), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = pedir(&app, Method::DELETE, &ficha_doc, Some(&vendedor), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/docs/papelera",
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let p = r.json();
    assert_eq!(p["dias"], 7);
    let en_papelera = p["documentos"]
        .as_array()
        .expect("lista")
        .iter()
        .find(|d| d["id"] == doc.as_str())
        .expect("está en la papelera")
        .clone();
    assert!(en_papelera["recuperable_hasta"].is_string());
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha_doc}/restaurar"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = pedir(&app, Method::DELETE, &ficha_doc, Some(&vendedor), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha_doc}/eliminar"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::FORBIDDEN,
        "ventas no elimina definitivamente"
    );
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha_doc}/eliminar"),
        Some(&jefe),
        None,
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::FORBIDDEN,
        "el jefe de compras no, en ventas"
    );
    let ficheros_antes = contar_ficheros(&directorio);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha_doc}/eliminar"),
        Some(&token_root),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(
        contar_ficheros(&directorio),
        ficheros_antes - 2,
        "sus dos versiones"
    );
    let r = pedir(&app, Method::GET, &ficha_doc, Some(&token_root), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Vaciar la papelera: sin `todo` respeta el plazo; con `todo`, se lleva todo.
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("{documentos}/{sensible}"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("{carpetas}/{subcarpeta}"),
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = pedir(
        &app,
        Method::POST,
        "/api/v1/docs/papelera/vaciar",
        Some(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::POST,
        "/api/v1/docs/papelera/vaciar",
        Some(&token_root),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{documentos}/{sensible}"),
        Some(&token_root),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "aún en plazo: no se ha borrado");
    let r = pedir(
        &app,
        Method::POST,
        "/api/v1/docs/papelera/vaciar?todo=true",
        Some(&token_root),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let v = r.json();
    assert!(v["documentos"].as_u64().unwrap_or(0) >= 1);
    assert!(v["carpetas"].as_u64().unwrap_or(0) >= 1);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{carpetas}/{subcarpeta}"),
        Some(&token_root),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- La auditoría guarda las consultas y las descargas (PI-94).
    let (descargas,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE modulo = 'docs' AND accion = 'descarga' \
         AND entidad_id = ?",
    )
    .bind(&doc)
    .fetch_one(&pool)
    .await
    .expect("auditoría");
    assert!(descargas >= 2);

    limpiar(&pool).await;
    let _ = std::fs::remove_dir_all(&directorio);
}

fn contar_ficheros(raiz: &std::path::Path) -> usize {
    fn recorrer(d: &std::path::Path) -> usize {
        std::fs::read_dir(d)
            .map(|it| {
                it.flatten()
                    .map(|e| {
                        let p = e.path();
                        if p.is_dir() { recorrer(&p) } else { 1 }
                    })
                    .sum()
            })
            .unwrap_or(0)
    }
    recorrer(raiz)
}
