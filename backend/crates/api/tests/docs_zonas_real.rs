//! Zona de documentos de cada cliente de principio a fin, contra una MariaDB real (RF-150,
//! RN-28): el cliente sube a la parte pública y ve solo lo suyo, lo cambia o lo borra durante
//! 30 minutos, y amaSón tiene además su parte privada.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); lo de prueba se
//! borra al empezar y al terminar, y los ficheros van a un directorio temporal.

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
const CLAVE_CLIENTE: &str = "mi-clave-de-cliente-2026";

async fn limpiar(pool: &MySqlPool) {
    for sql in [
        // Documentos de las zonas de prueba y de sus subcarpetas; versiones en cascada.
        "DELETE d FROM docs_documento d JOIN docs_carpeta c ON c.id = d.carpeta_id \
         WHERE c.id IN (SELECT id FROM (SELECT id FROM docs_carpeta WHERE cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE 'prueba-zona-%@cliente.example')) z) OR c.carpeta_padre_id IN (SELECT id FROM (SELECT id FROM docs_carpeta WHERE cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE 'prueba-zona-%@cliente.example')) z)",
        "DELETE FROM docs_carpeta WHERE zona IS NULL AND carpeta_padre_id IN (SELECT id FROM (SELECT id FROM docs_carpeta WHERE cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE 'prueba-zona-%@cliente.example')) z)",
        "DELETE FROM docs_carpeta WHERE zona IN ('privada', 'publica') AND cliente_id IN (SELECT id FROM (SELECT id FROM terceros_cliente WHERE email LIKE 'prueba-zona-%@cliente.example') f)",
        "DELETE FROM docs_carpeta WHERE zona = 'cliente' AND cliente_id IN (SELECT id FROM (SELECT id FROM terceros_cliente WHERE email LIKE 'prueba-zona-%@cliente.example') f)",
        "DELETE m FROM terceros_solicitud_mensaje m JOIN terceros_solicitud s ON s.id = m.solicitud_id \
         WHERE s.email LIKE 'prueba-zona-%@cliente.example'",
        "DELETE FROM terceros_solicitud WHERE email LIKE 'prueba-zona-%@cliente.example'",
        "UPDATE terceros_cliente SET usuario_id = NULL WHERE email LIKE 'prueba-zona-%@cliente.example'",
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login LIKE 'prueba-zona-%'",
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-zona-%'",
        "DELETE d FROM terceros_direccion d \
         JOIN terceros_cliente_direccion cd ON cd.direccion_id = d.id \
         JOIN terceros_cliente c ON c.id = cd.cliente_id \
         WHERE c.email LIKE 'prueba-zona-%@cliente.example'",
        "DELETE FROM terceros_cliente WHERE email LIKE 'prueba-zona-%@cliente.example'",
        "DELETE d FROM terceros_direccion d \
         LEFT JOIN terceros_cliente_direccion cd ON cd.direccion_id = d.id \
         WHERE cd.id IS NULL AND d.linea1 LIKE 'Calle de la Zona%'",
    ] {
        let _ = sqlx::query(sql).execute(pool).await;
    }
}

struct Respuesta {
    status: StatusCode,
    bytes: Vec<u8>,
}

impl Respuesta {
    fn json(&self) -> Value {
        if self.bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
        }
    }
}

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
    let bytes = to_bytes(r.into_body(), 1 << 22)
        .await
        .expect("cuerpo")
        .to_vec();
    Respuesta { status, bytes }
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

fn id(r: &Respuesta) -> String {
    r.json()["id"].as_str().expect("id como texto").to_string()
}

/// Entra con el superadministrador, cambia la contraseña inicial y devuelve el token.
async fn entrar_root(app: &Router, correo: &str) -> String {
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

/// Da de alta un cliente por solicitud (PI-68) y devuelve el identificador de su ficha y el token
/// de su sesión.
async fn cliente(app: &Router, root: &str, email: &str, documento: &str) -> (String, String) {
    let r = pedir(
        app,
        Method::POST,
        "/api/v1/terceros/solicitudes/alta-cliente",
        None,
        Some(json!({
            "tipo": "particular",
            "nombre": "Cliente",
            "apellidos": "De la Zona",
            "documento_fiscal": documento,
            "email": email,
            "telefono": "600000000",
            "direccion": {
                "linea1": "Calle de la Zona 3",
                "codigo_postal": "29001",
                "localidad": "Málaga",
                "provincia": "Málaga"
            },
            "contrasena": CLAVE_CLIENTE
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json());
    let solicitud = id(&r);
    let r = pedir(
        app,
        Method::POST,
        &format!("/api/v1/terceros/solicitudes/{solicitud}/aprobar-alta"),
        Some(root),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    let ficha = r.json()["ficha_id"].as_str().expect("ficha").to_string();
    let r = pedir(
        app,
        Method::POST,
        "/api/v1/ident/sesion",
        None,
        Some(json!({ "correo": email, "contrasena": CLAVE_CLIENTE, "tipo": "aplicacion" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    (
        ficha,
        r.json()["token"].as_str().expect("token").to_string(),
    )
}

fn nombres(zona: &Value) -> Vec<String> {
    zona["archivos"]
        .as_array()
        .expect("archivos")
        .iter()
        .map(|a| a["nombre"].as_str().expect("nombre").to_string())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn zona_de_documentos_del_cliente() {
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

    let directorio = std::env::temp_dir().join(format!("amason-docs-zonas-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directorio);
    api::docs::fijar_almacen(docs::almacen::Almacen::new(&directorio));

    let root = "prueba-zona-root@amason.example";
    ServicioIdent::new(pool.clone())
        .crear_primer_superadministrador(root, "Raíz de prueba", CLAVE_INICIAL)
        .await
        .expect("primer superadministrador");
    let estado = EstadoApp {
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
    let app = api::router_con_limites(estado, api::LimitesPeticiones::sin_limite());
    let token_root = entrar_root(&app, root).await;
    let (ficha_ana, ana) = cliente(
        &app,
        &token_root,
        "prueba-zona-ana@cliente.example",
        "12345678Z",
    )
    .await;
    let (_, beto) = cliente(
        &app,
        &token_root,
        "prueba-zona-beto@cliente.example",
        "87654321X",
    )
    .await;

    // --- Quien no es cliente no tiene zona; el cliente no entra en la gestión documental.
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/docs/mi-zona",
        Some(&token_root),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.json());
    let r = pedir(&app, Method::GET, "/api/v1/docs/carpetas", Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.json());

    // --- La primera vez se crea su zona: solo ve la parte pública, vacía.
    let r = pedir(&app, Method::GET, "/api/v1/docs/mi-zona", Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    let zona = r.json();
    assert_eq!(zona["minutos_para_cambiar"], 30);
    assert_eq!(zona["carpetas"].as_array().map(Vec::len), Some(1));
    assert_eq!(zona["carpetas"][0]["nombre"], "Pública");
    assert!(nombres(&zona).is_empty());
    let publica = zona["publica_id"].as_str().expect("pública").to_string();

    // --- Sube una factura escaneada.
    let subir = |token: String, ruta: String, datos: &'static [u8]| {
        let app = app.clone();
        async move {
            enviar(
                &app,
                Method::POST,
                &ruta,
                Some(&token),
                Some(("application/pdf", datos.to_vec())),
            )
            .await
        }
    };
    let r = subir(
        ana.clone(),
        "/api/v1/docs/mi-zona/archivos?nombre=Factura%20escaneada.pdf".into(),
        b"%PDF factura",
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json());
    let factura = id(&r);

    // --- amaSón abre la misma zona: tiene la parte privada y la pública, y la carpeta del
    //     cliente no se renombra ni va a la papelera.
    let r = pedir(
        &app,
        Method::POST,
        &format!("/api/v1/docs/clientes/{ficha_ana}/zona"),
        Some(&token_root),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    let z = r.json();
    assert_eq!(z["publica_id"], publica.as_str());
    let privada = z["privada_id"].as_str().expect("privada").to_string();
    let carpeta_cliente = z["carpeta_id"].as_str().expect("carpeta").to_string();
    let r = pedir(
        &app,
        Method::GET,
        &format!("/api/v1/docs/carpetas/{carpeta_cliente}"),
        Some(&token_root),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    assert_eq!(r.json()["zona"], "cliente");
    assert!(r.json()["nombre"].as_str().expect("nombre").ends_with(")"));
    for (metodo, ruta, cuerpo) in [
        (
            Method::PATCH,
            format!("/api/v1/docs/carpetas/{carpeta_cliente}"),
            Some(json!({ "nombre": "Otro nombre" })),
        ),
        (
            Method::DELETE,
            format!("/api/v1/docs/carpetas/{publica}"),
            None,
        ),
    ] {
        let r = pedir(&app, metodo, &ruta, Some(&token_root), cuerpo).await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.json());
    }
    // La factura del cliente está en la pública, a la vista de amaSón.
    let r = pedir(
        &app,
        Method::GET,
        &format!("/api/v1/docs/documentos?carpeta_id={publica}"),
        Some(&token_root),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    assert_eq!(r.json()["total"], 1);

    // --- amaSón guarda un documento en la privada y otro en la pública, y prepara una
    //     subcarpeta en la pública. El cliente ve la subcarpeta, pero ninguno de los dos.
    for (carpeta, nombre) in [(&privada, "Interno.pdf"), (&publica, "Aviso.pdf")] {
        let r = enviar(
            &app,
            Method::POST,
            &format!("/api/v1/docs/documentos?carpeta_id={carpeta}&nombre={nombre}"),
            Some(&token_root),
            Some(("application/pdf", b"%PDF amason".to_vec())),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.json());
    }
    let r = pedir(
        &app,
        Method::POST,
        "/api/v1/docs/carpetas",
        Some(&token_root),
        Some(json!({ "nombre": "Facturas", "carpeta_padre_id": publica })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json());
    let facturas = id(&r);
    let zona = pedir(&app, Method::GET, "/api/v1/docs/mi-zona", Some(&ana), None)
        .await
        .json();
    assert_eq!(zona["carpetas"].as_array().map(Vec::len), Some(2));
    assert_eq!(nombres(&zona), ["Factura escaneada.pdf"]);

    // --- Si el nombre está ocupado (por algo que no ve), se le añade un número.
    let r = subir(
        ana.clone(),
        format!("/api/v1/docs/mi-zona/archivos?nombre=Aviso.pdf&carpeta_id={publica}"),
        b"%PDF del cliente",
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json());
    let aviso = id(&r);
    let r = subir(
        ana.clone(),
        format!("/api/v1/docs/mi-zona/archivos?nombre=Albaran.pdf&carpeta_id={facturas}"),
        b"%PDF albaran",
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json());
    // A la privada no puede subir: para él no existe.
    let r = subir(
        ana.clone(),
        format!("/api/v1/docs/mi-zona/archivos?nombre=x.pdf&carpeta_id={privada}"),
        b"%PDF x",
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.json());
    let zona = pedir(&app, Method::GET, "/api/v1/docs/mi-zona", Some(&ana), None)
        .await
        .json();
    let mut vistos = nombres(&zona);
    vistos.sort();
    assert_eq!(
        vistos,
        ["Albaran.pdf", "Aviso (2).pdf", "Factura escaneada.pdf"]
    );
    assert!(zona["archivos"][0]["cambiable_hasta"].is_string());

    // --- Otro cliente no ve ni toca lo de Ana.
    let ruta_factura = format!("/api/v1/docs/mi-zona/archivos/{factura}");
    let r = pedir(
        &app,
        Method::GET,
        &format!("{ruta_factura}/contenido"),
        Some(&beto),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = pedir(&app, Method::DELETE, &ruta_factura, Some(&beto), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let zona_beto = pedir(&app, Method::GET, "/api/v1/docs/mi-zona", Some(&beto), None)
        .await
        .json();
    assert!(nombres(&zona_beto).is_empty());

    // --- Dentro de los 30 minutos: cambia el nombre, sustituye el fichero y lo descarga.
    let r = pedir(
        &app,
        Method::PATCH,
        &ruta_factura,
        Some(&ana),
        Some(json!({ "nombre": "Factura noviembre.pdf" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.json());
    let r = enviar(
        &app,
        Method::PUT,
        &format!("{ruta_factura}/contenido"),
        Some(&ana),
        Some(("application/pdf", b"%PDF corregida".to_vec())),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json());
    assert_eq!(r.json()["numero"], 2);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{ruta_factura}/contenido"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.bytes, b"%PDF corregida");
    // Y borra el aviso: va a la papelera, donde amaSón lo puede recuperar.
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("/api/v1/docs/mi-zona/archivos/{aviso}"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.json());
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/docs/papelera",
        Some(&token_root),
        None,
    )
    .await;
    assert!(
        r.json()["documentos"]
            .as_array()
            .expect("papelera")
            .iter()
            .any(|d| d["id"] == aviso.as_str())
    );

    // --- Pasados los 30 minutos ya no puede: tiene que pedírselo a amaSón (RN-28).
    sqlx::query(
        "UPDATE docs_documento SET creado_en = CURRENT_TIMESTAMP(3) - INTERVAL 31 MINUTE \
         WHERE id = ?",
    )
    .bind(factura.parse::<u64>().expect("id"))
    .execute(&pool)
    .await
    .expect("envejece");
    let r = pedir(&app, Method::DELETE, &ruta_factura, Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.json());
    assert!(
        r.json()["detail"].to_string().contains("30 minutos"),
        "{}",
        r.json()
    );
    let r = pedir(
        &app,
        Method::PATCH,
        &ruta_factura,
        Some(&ana),
        Some(json!({ "nombre": "Otra.pdf" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.json());
    // Sigue pudiendo verla y descargarla; amaSón sí puede cambiarla.
    let r = pedir(
        &app,
        Method::GET,
        &format!("{ruta_factura}/contenido"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("/api/v1/docs/documentos/{factura}"),
        Some(&token_root),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.json());

    limpiar(&pool).await;
    let _ = sqlx::query("DELETE FROM ident_usuario WHERE login = ?")
        .bind(root)
        .execute(&pool)
        .await;
    let _ = std::fs::remove_dir_all(&directorio);
}
