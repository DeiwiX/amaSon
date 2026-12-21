//! Rutas de `terceros` de principio a fin, contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); los usuarios,
//! los clientes y los proveedores de prueba se borran al empezar y al terminar.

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
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-api-%@amason.example'",
        "DELETE d FROM terceros_direccion d \
         JOIN terceros_cliente_direccion cd ON cd.direccion_id = d.id \
         JOIN terceros_cliente c ON c.id = cd.cliente_id \
         WHERE c.email LIKE 'prueba-api-%@cliente.example'",
        "DELETE FROM terceros_cliente WHERE email LIKE 'prueba-api-%@cliente.example'",
        "DELETE FROM terceros_proveedor WHERE email LIKE 'prueba-api-%@proveedor.example'",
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
         WHERE cd.id IS NULL AND d.linea1 LIKE 'Calle de la Prueba%'",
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
async fn clientes_y_proveedores_por_http() {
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

    let root = "prueba-api-root@amason.example";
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
    let clientes = "/api/v1/terceros/clientes";

    // --- Sin sesión, 401; con el módulo inactivo, la ruta no existe (ADR-0005).
    let r = pedir(&app, Method::GET, clientes, Con::Nada, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.tipo, "application/problem+json");
    let solo_ident = api::router(estado(&["ident"]));
    let r = pedir(&solo_ident, Method::GET, clientes, Con::Nada, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- El superadministrador crea un vendedor y un comprador.
    let token_root = entrar(&app, root).await;
    for (correo, rol, departamento) in [
        ("prueba-api-vende@amason.example", "VENTAS", "VENT"),
        ("prueba-api-compra@amason.example", "COMPRAS", "COMP"),
    ] {
        let r = pedir(
            &app,
            Method::POST,
            "/api/v1/ident/usuarios",
            Con::Bearer(&token_root),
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
    }
    let vendedor = entrar(&app, "prueba-api-vende@amason.example").await;
    let comprador = entrar(&app, "prueba-api-compra@amason.example").await;

    // --- Alta: 201 con id y código; compras no puede; datos no válidos, 422 con el campo.
    let alta = |documento: &str, email: &str| {
        json!({
            "tipo": "particular",
            "nombre": "Ana",
            "apellidos": "Prueba López",
            "documento_fiscal": documento,
            "email": email,
            "telefono": "600 123 456",
            "direccion": {
                "linea1": "Calle de la Prueba 1",
                "codigo_postal": "28001",
                "localidad": "Madrid",
                "provincia": "Madrid",
            },
        })
    };
    let ana = "prueba-api-ana@cliente.example";
    let r = pedir(
        &app,
        Method::POST,
        clientes,
        Con::Bearer(&vendedor),
        Some(alta("12345678Z", ana)),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let id = r.cuerpo["id"].as_str().expect("id como texto").to_string();
    assert!(
        r.cuerpo["codigo"]
            .as_str()
            .is_some_and(|c| c.starts_with("CLI-"))
    );
    let ficha = format!("{clientes}/{id}");
    let r = pedir(
        &app,
        Method::POST,
        clientes,
        Con::Bearer(&comprador),
        Some(alta("00000000T", "prueba-api-otro@cliente.example")),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::POST,
        clientes,
        Con::Bearer(&vendedor),
        Some(alta("12345678A", "prueba-api-otro@cliente.example")),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "documento_fiscal");
    let r = pedir(
        &app,
        Method::POST,
        clientes,
        Con::Bearer(&vendedor),
        Some(alta("00000000T", ana)),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::POST,
        clientes,
        Con::Bearer(&vendedor),
        Some(json!({ "tipo": "particular", "nombre": "Sin datos" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["codigo"], "cuerpo_no_valido");

    // --- Ficha y listado.
    let r = pedir(&app, Method::GET, &ficha, Con::Bearer(&vendedor), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["documento_fiscal"], "12345678Z");
    assert_eq!(r.cuerpo["telefono"], "600123456");
    assert_eq!(r.cuerpo["direccion"]["pais"], "ES");
    assert_eq!(r.cuerpo["estado"], "alta");
    assert!(r.cuerpo.get("fecha_baja").is_none());
    let r = pedir(&app, Method::GET, &ficha, Con::Bearer(&comprador), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // PI-94: la lectura denegada queda en la auditoría una sola vez, con la ruta y el permiso.
    let ruta = ficha.trim_start_matches("/api/v1");
    let apuntes: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT modulo, CAST(accion AS CHAR), CAST(resultado AS CHAR), valores_despues \
         FROM nucleo_auditoria WHERE entidad = ?",
    )
    .bind(ruta)
    .fetch_all(&pool)
    .await
    .expect("apuntes");
    assert_eq!(apuntes.len(), 1, "{apuntes:?}");
    let (modulo, accion, resultado, despues) = &apuntes[0];
    assert_eq!(
        (modulo.as_str(), accion.as_str(), resultado.as_str()),
        ("terceros", "consulta", "denegado")
    );
    assert!(
        despues
            .as_deref()
            .is_some_and(|d| d.contains("terceros.clientes_ver"))
    );
    let r = pedir(
        &app,
        Method::GET,
        &format!("{clientes}/abc"),
        Con::Bearer(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{clientes}?buscar=prueba-api-ana&estado=alta&tipo=particular"),
        Con::Bearer(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    assert_eq!(r.cuerpo["datos"][0]["id"], id);
    assert!(r.cuerpo["datos"][0].get("documento_fiscal").is_none());
    let r = pedir(
        &app,
        Method::GET,
        &format!("{clientes}?estado=dudoso"),
        Con::Bearer(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["codigo"], "consulta_no_valida");

    // --- Modificar, baja con motivo y reactivación.
    let r = pedir(
        &app,
        Method::PATCH,
        &ficha,
        Con::Bearer(&vendedor),
        Some(json!({ "telefono": "+34 611 222 333", "nombre": "Ana María" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::PATCH,
        &ficha,
        Con::Bearer(&vendedor),
        Some(json!({ "email": "sin-arroba" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "email");
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("{ficha}?motivo=Ya%20no%20compra"),
        Con::Bearer(&vendedor),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(&app, Method::GET, &ficha, Con::Bearer(&vendedor), None).await;
    assert_eq!(r.cuerpo["estado"], "baja");
    assert_eq!(r.cuerpo["motivo_baja"], "Ya no compra");
    assert_eq!(r.cuerpo["nombre"], "Ana María");
    assert_eq!(r.cuerpo["telefono"], "+34611222333");
    let r = pedir(&app, Method::DELETE, &ficha, Con::Bearer(&vendedor), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let reactivar = format!("{ficha}/reactivar");
    let r = pedir(
        &app,
        Method::POST,
        &reactivar,
        Con::Bearer(&comprador),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(&app, Method::POST, &reactivar, Con::Bearer(&vendedor), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = pedir(&app, Method::POST, &reactivar, Con::Bearer(&vendedor), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);

    // --- Proveedores: los lleva compras; ventas no los ve.
    let proveedores = "/api/v1/terceros/proveedores";
    let r = pedir(&app, Method::GET, proveedores, Con::Nada, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let alta = |documento: &str, email: &str| {
        json!({
            "razon_social": "Suministros de Prueba, S. A.",
            "documento_fiscal": documento,
            "email": email,
            "telefono": "910 000 000",
            "direccion": {
                "linea1": "Poligono de la Prueba, nave 1",
                "codigo_postal": "28001",
                "localidad": "Madrid",
                "provincia": "Madrid",
            },
            "condiciones": "Pago a 30 días.",
        })
    };
    let uno = "prueba-api-uno@proveedor.example";
    let r = pedir(
        &app,
        Method::POST,
        proveedores,
        Con::Bearer(&comprador),
        Some(alta("A58818501", uno)),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let id = r.cuerpo["id"].as_str().expect("id como texto").to_string();
    assert!(
        r.cuerpo["codigo"]
            .as_str()
            .is_some_and(|c| c.starts_with("PRV-"))
    );
    let ficha = format!("{proveedores}/{id}");
    let r = pedir(
        &app,
        Method::POST,
        proveedores,
        Con::Bearer(&vendedor),
        Some(alta("00000000T", "prueba-api-otro@proveedor.example")),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::POST,
        proveedores,
        Con::Bearer(&comprador),
        Some(alta("A58818502", "prueba-api-otro@proveedor.example")),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "documento_fiscal");
    let r = pedir(
        &app,
        Method::POST,
        proveedores,
        Con::Bearer(&comprador),
        Some(alta("00000000T", uno)),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(&app, Method::GET, &ficha, Con::Bearer(&comprador), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["documento_fiscal"], "A58818501");
    assert_eq!(r.cuerpo["condiciones"], "Pago a 30 días.");
    assert_eq!(r.cuerpo["direccion"]["pais"], "ES");
    let r = pedir(&app, Method::GET, &ficha, Con::Bearer(&vendedor), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{proveedores}/abc"),
        Con::Bearer(&comprador),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{proveedores}?buscar=prueba-api-uno&estado=alta"),
        Con::Bearer(&comprador),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    assert_eq!(r.cuerpo["datos"][0]["id"], id);
    assert!(r.cuerpo["datos"][0].get("documento_fiscal").is_none());
    let r = pedir(
        &app,
        Method::PATCH,
        &ficha,
        Con::Bearer(&comprador),
        Some(json!({ "telefono": "+34 911 222 333", "condiciones": "" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("{ficha}?motivo=Cierra%20el%20negocio"),
        Con::Bearer(&comprador),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(&app, Method::GET, &ficha, Con::Bearer(&comprador), None).await;
    assert_eq!(r.cuerpo["estado"], "baja");
    assert_eq!(r.cuerpo["motivo_baja"], "Cierra el negocio");
    assert_eq!(r.cuerpo["telefono"], "+34911222333");
    assert!(r.cuerpo.get("condiciones").is_none());
    let reactivar = format!("{ficha}/reactivar");
    let r = pedir(&app, Method::POST, &reactivar, Con::Bearer(&vendedor), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::POST,
        &reactivar,
        Con::Bearer(&comprador),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = pedir(
        &app,
        Method::POST,
        &reactivar,
        Con::Bearer(&comprador),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);

    limpiar(&pool).await;
}
