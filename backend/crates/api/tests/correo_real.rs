//! Rutas de `correo` de principio a fin, contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); los usuarios, los
//! buzones, los correos y las solicitudes de prueba se borran al empezar y al terminar.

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
const CONFIANZA: &str = "prueba-api-confianza@externo.example";
const PROVEEDOR: &str = "prueba-api-correo@proveedor.example";

async fn limpiar(pool: &MySqlPool) {
    for sql in [
        "DELETE FROM terceros_solicitud WHERE email LIKE 'prueba-api-%@externo.example'",
        "DELETE FROM terceros_proveedor WHERE email LIKE 'prueba-api-%@externo.example'",
        "DELETE m FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
         JOIN ident_usuario u ON u.id = b.usuario_id \
         WHERE u.login LIKE 'prueba-api-%@amason.example'",
        "DELETE b FROM correo_buzon b JOIN ident_usuario u ON u.id = b.usuario_id \
         WHERE u.login LIKE 'prueba-api-%@amason.example'",
        "DELETE FROM correo_contacto_confianza WHERE email LIKE 'prueba-api-%@externo.example'",
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login LIKE 'prueba-api-%@amason.example'",
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-api-%@amason.example'",
        "DELETE FROM terceros_proveedor WHERE email LIKE 'prueba-api-%@proveedor.example'",
        "DELETE d FROM terceros_direccion d \
         LEFT JOIN terceros_proveedor p ON p.direccion_id = d.id \
         WHERE p.id IS NULL AND d.linea1 LIKE 'Poligono de la Prueba%'",
    ] {
        sqlx::query(sql).execute(pool).await.expect("limpieza");
    }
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
async fn entrar(app: &Router, pool: &MySqlPool, correo: &str) -> String {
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
    // Sin el correo de bienvenida de ese primer cambio: la prueba cuenta los correos del buzón.
    sqlx::query(
        "DELETE m FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
         JOIN ident_usuario u ON u.id = b.usuario_id \
         WHERE u.login = ? AND m.message_id LIKE '<bienvenida-%'",
    )
    .bind(correo)
    .execute(pool)
    .await
    .expect("quitar la bienvenida");
    token
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn correo_entre_trabajadores_por_http() {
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
    registro.registrar(correo::ModuloCorreo).expect("correo");
    let codigos = ["ident", "docs", "terceros", "puntos", "correo"];
    let activos = registro
        .resolver(&codigos.map(str::to_string))
        .expect("resuelve");
    bd::migrar(&pool, &activos).await.expect("migra");
    limpiar(&pool).await;

    let root = "prueba-api-correo-root@amason.example";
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
    // Sin límite de peticiones: la prueba entra muchas veces seguidas (los límites, en QA-01/QA-02).
    let app = api::router_con_limites(estado(&codigos), api::LimitesPeticiones::sin_limite());
    let buzon = "/api/v1/correo/buzon";
    let mensajes = "/api/v1/correo/mensajes";

    // --- Sin sesión, 401; con el módulo inactivo, la ruta no existe (ADR-0005).
    let r = pedir(&app, Method::GET, buzon, Con::Nada, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.tipo, "application/problem+json");
    let sin_correo = api::router(estado(&["ident", "docs", "terceros"]));
    let r = pedir(&sin_correo, Method::GET, buzon, Con::Nada, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Tres trabajadores, un proveedor de alta y un contacto de confianza.
    let token_root = entrar(&app, &pool, root).await;
    let ana = "prueba-api-correo-ana@amason.example";
    let luis = "prueba-api-correo-luis@amason.example";
    let jefa = "prueba-api-correo-jefa@amason.example";
    for (correo, nombre, rol, departamento) in [
        (ana, "Ana de Prueba", "VENTAS", "VENT"),
        (luis, "Luis de Prueba", "COMPRAS", "COMP"),
        (jefa, "Jefa de Prueba", "JEFE_DEPTO", "VENT"),
    ] {
        let r = pedir(
            &app,
            Method::POST,
            "/api/v1/ident/usuarios",
            Con::Bearer(&token_root),
            Some(json!({
                "correo": correo,
                "nombre_visible": nombre,
                "tipo": "interno",
                "rol": rol,
                "departamento": departamento,
                "contrasena_inicial": CLAVE_INICIAL,
            })),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    }
    let t_ana = entrar(&app, &pool, ana).await;
    let t_luis = entrar(&app, &pool, luis).await;
    let t_jefa = entrar(&app, &pool, jefa).await;
    let r = pedir(
        &app,
        Method::POST,
        "/api/v1/terceros/proveedores",
        Con::Bearer(&token_root),
        Some(json!({
            "razon_social": "Suministros de Prueba, S. A.",
            "documento_fiscal": "A58818501",
            "email": PROVEEDOR,
            "telefono": "910 000 000",
            "direccion": {
                "linea1": "Poligono de la Prueba, nave 1",
                "codigo_postal": "28001",
                "localidad": "Madrid",
                "provincia": "Madrid",
            },
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    sqlx::query("INSERT INTO correo_contacto_confianza (email, nombre) VALUES (?, 'Contacto')")
        .bind(CONFIANZA)
        .execute(&pool)
        .await
        .expect("contacto de confianza");

    // --- Todo trabajador tiene buzón con su correo corporativo (RF-95).
    let r = pedir(&app, Method::GET, buzon, Con::Bearer(&t_ana), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["direccion"], ana);
    assert_eq!(r.cuerpo["nombre"], "Ana de Prueba");
    assert_eq!(r.cuerpo["no_leidos"], 0);
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/correo/destinatarios?buscar=prueba-api-correo-",
        Con::Bearer(&t_ana),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let sugeridos: Vec<&str> = r
        .cuerpo
        .as_array()
        .expect("lista")
        .iter()
        .filter_map(|p| p["correo"].as_str())
        .collect();
    assert!(sugeridos.contains(&luis) && sugeridos.contains(&jefa));
    assert!(!sugeridos.contains(&ana));

    // --- Enviar: copia en «enviados» de Ana y en «entrada» de Luis y de la jefa.
    let enviar = |para: Vec<&str>, cuerpo: &str| json!({ "para": para, "asunto": "Pedido de prueba", "cuerpo": cuerpo });
    let r = pedir(
        &app,
        Method::POST,
        mensajes,
        Con::Bearer(&t_ana),
        Some(json!({
            "para": [" Prueba-Api-Correo-Luis@Amason.example "],
            "cc": [jefa, luis],
            "asunto": "  Pedido de prueba  ",
            "cuerpo": "Hola, Luis:\n\n¿puedes mirar el pedido?\n",
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let enviado = r.cuerpo["id"].as_str().expect("id como texto").to_string();
    let r = pedir(
        &app,
        Method::GET,
        &format!("{mensajes}?carpeta=enviados"),
        Con::Bearer(&t_ana),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    let m = &r.cuerpo["datos"][0];
    assert_eq!(m["id"], enviado);
    assert_eq!(m["saliente"], true);
    assert_eq!(m["leido"], true);
    assert_eq!(m["asunto"], "Pedido de prueba");
    assert_eq!(m["extracto"], "Hola, Luis: ¿puedes mirar el pedido?");
    assert_eq!(m["para"].as_array().map(Vec::len), Some(1));
    assert_eq!(m["para"][0]["correo"], luis);
    assert_eq!(m["para"][0]["nombre"], "Luis de Prueba");
    assert_eq!(m["cc"][0]["correo"], jefa);
    assert!(m.get("cuerpo").is_none());
    let hilo = m["hilo"].as_str().expect("hilo").to_string();

    let r = pedir(&app, Method::GET, buzon, Con::Bearer(&t_luis), None).await;
    assert_eq!(r.cuerpo["no_leidos"], 1);
    let r = pedir(&app, Method::GET, mensajes, Con::Bearer(&t_luis), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    let recibido = r.cuerpo["datos"][0]["id"].as_str().expect("id").to_string();
    assert_ne!(recibido, enviado);
    let de_luis = format!("{mensajes}/{recibido}");
    let r = pedir(&app, Method::GET, &de_luis, Con::Bearer(&t_luis), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["de"]["correo"], ana);
    assert_eq!(r.cuerpo["de"]["nombre"], "Ana de Prueba");
    assert_eq!(
        r.cuerpo["cuerpo"],
        "Hola, Luis:\n\n¿puedes mirar el pedido?"
    );
    assert_eq!(r.cuerpo["saliente"], false);
    assert_eq!(r.cuerpo["leido"], false);
    assert_eq!(r.cuerpo["carpeta"], "entrada");
    assert_eq!(r.cuerpo["hilo"], hilo);
    let r = pedir(&app, Method::GET, mensajes, Con::Bearer(&t_jefa), None).await;
    assert_eq!(r.cuerpo["total"], 1);

    // --- Cada uno ve solo su buzón.
    let r = pedir(&app, Method::GET, &de_luis, Con::Bearer(&t_ana), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{mensajes}/abc"),
        Con::Bearer(&t_ana),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Leído y destacado.
    let r = pedir(
        &app,
        Method::PATCH,
        &de_luis,
        Con::Bearer(&t_luis),
        Some(json!({ "leido": true, "destacado": true })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(&app, Method::GET, buzon, Con::Bearer(&t_luis), None).await;
    assert_eq!(r.cuerpo["no_leidos"], 0);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{mensajes}?no_leidos=true"),
        Con::Bearer(&t_luis),
        None,
    )
    .await;
    assert_eq!(r.cuerpo["total"], 0);
    let r = pedir(&app, Method::GET, &de_luis, Con::Bearer(&t_luis), None).await;
    assert_eq!(r.cuerpo["destacado"], true);
    let r = pedir(
        &app,
        Method::PATCH,
        &de_luis,
        Con::Bearer(&t_luis),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = pedir(
        &app,
        Method::PATCH,
        &de_luis,
        Con::Bearer(&t_ana),
        Some(json!({ "leido": false })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Responder: la respuesta entra en la misma conversación.
    let r = pedir(
        &app,
        Method::POST,
        mensajes,
        Con::Bearer(&t_luis),
        Some(json!({
            "para": [ana],
            "asunto": "Re: Pedido de prueba",
            "cuerpo": "Mirado. Todo bien.",
            "responde_a": recibido,
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{mensajes}/{enviado}/hilo"),
        Con::Bearer(&t_ana),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let conversacion = r.cuerpo.as_array().expect("lista");
    assert_eq!(conversacion.len(), 2);
    assert_eq!(conversacion[0]["id"], enviado);
    assert_eq!(conversacion[1]["cuerpo"], "Mirado. Todo bien.");
    assert_eq!(conversacion[1]["hilo"], hilo);
    assert_eq!(conversacion[1]["de"]["correo"], luis);
    let r = pedir(
        &app,
        Method::POST,
        mensajes,
        Con::Bearer(&t_ana),
        Some(json!({ "para": [luis], "cuerpo": "Otra cosa", "responde_a": recibido })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "responde_a");

    // --- Validaciones: sin destinatario, sin texto, a uno mismo y a un desconocido (RN-19).
    for (cuerpo, campo) in [
        (json!({ "para": [], "cuerpo": "Hola" }), "para"),
        (json!({ "para": [luis], "cuerpo": "  " }), "cuerpo"),
        (json!({ "para": [ana], "cuerpo": "Hola" }), "para"),
        (json!({ "para": ["sin-arroba"], "cuerpo": "Hola" }), "para"),
        (
            json!({ "para": [luis], "cc": ["nadie@otro.example"], "cuerpo": "Hola" }),
            "cc",
        ),
    ] {
        let r = pedir(
            &app,
            Method::POST,
            mensajes,
            Con::Bearer(&t_ana),
            Some(cuerpo),
        )
        .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["campo"], campo, "{}", r.cuerpo);
    }
    let r = pedir(&app, Method::GET, mensajes, Con::Bearer(&t_luis), None).await;
    assert_eq!(r.cuerpo["total"], 1, "un envío rechazado no llega a nadie");
    let r = pedir(
        &app,
        Method::POST,
        mensajes,
        Con::Bearer(&t_ana),
        Some(json!({ "asunto": "Sin datos" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["codigo"], "cuerpo_no_valido");

    // --- Externos: a un colaborador validado escribe cualquiera (RF-95); a un contacto de
    //     confianza, solo los rangos superiores (RN-20).
    let r = pedir(
        &app,
        Method::POST,
        mensajes,
        Con::Bearer(&t_ana),
        Some(enviar(vec![PROVEEDOR], "Buenos días.")),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::POST,
        mensajes,
        Con::Bearer(&t_ana),
        Some(enviar(vec![CONFIANZA], "Buenos días.")),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let (accion, resultado): (String, String) = sqlx::query_as(
        "SELECT CAST(accion AS CHAR), CAST(resultado AS CHAR) FROM nucleo_auditoria \
         WHERE entidad = 'correo_mensaje' ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .expect("apunte del envío denegado");
    assert_eq!((accion.as_str(), resultado.as_str()), ("alta", "denegado"));
    let r = pedir(
        &app,
        Method::POST,
        mensajes,
        Con::Bearer(&t_jefa),
        Some(enviar(vec![CONFIANZA], "Buenos días.")),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{mensajes}?carpeta=enviados&buscar=proveedor.example"),
        Con::Bearer(&t_ana),
        None,
    )
    .await;
    assert_eq!(r.cuerpo["total"], 1);
    assert!(r.cuerpo["datos"][0]["para"][0].get("nombre").is_none());

    // --- Papelera: no borra y se puede restaurar (RNF-08).
    let r = pedir(&app, Method::DELETE, &de_luis, Con::Bearer(&t_luis), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(&app, Method::GET, mensajes, Con::Bearer(&t_luis), None).await;
    assert_eq!(r.cuerpo["total"], 0);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{mensajes}?carpeta=papelera"),
        Con::Bearer(&t_luis),
        None,
    )
    .await;
    assert_eq!(r.cuerpo["total"], 1);
    let r = pedir(&app, Method::DELETE, &de_luis, Con::Bearer(&t_luis), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let restaurar = format!("{de_luis}/restaurar");
    let r = pedir(&app, Method::POST, &restaurar, Con::Bearer(&t_luis), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(&app, Method::POST, &restaurar, Con::Bearer(&t_luis), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(&app, Method::GET, &de_luis, Con::Bearer(&t_luis), None).await;
    assert_eq!(r.cuerpo["carpeta"], "entrada");

    // --- Formato de la consulta.
    let r = pedir(
        &app,
        Method::GET,
        &format!("{mensajes}?carpeta=otra"),
        Con::Bearer(&t_ana),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{mensajes}?tam=500"),
        Con::Bearer(&t_ana),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "tam");

    // --- Correo de fuera (PI-86): el de un no registrado no se entrega; abre una solicitud
    //     en la cola única, con una sola pendiente por remitente (RF-98).
    let entrada = "/api/v1/correo/entrada";
    let solicitudes = "/api/v1/terceros/solicitudes";
    let nueva = "prueba-api-nueva@externo.example";
    let escribir = |email: &str, texto: &str| {
        json!({
            "nombre": "Empresa de Prueba, S. L.",
            "email": email,
            "telefono": "600 111 222",
            "para": luis,
            "asunto": "Queremos vender con vosotros",
            "cuerpo": texto,
        })
    };
    for texto in [
        "Buenos días, somos una empresa nueva.",
        "¿Habéis podido verlo?",
    ] {
        let r = pedir(
            &app,
            Method::POST,
            entrada,
            Con::Nada,
            Some(escribir(nueva, texto)),
        )
        .await;
        assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    }
    let r = pedir(&app, Method::GET, mensajes, Con::Bearer(&t_luis), None).await;
    assert_eq!(r.cuerpo["total"], 1, "a Luis no le llega nada (RN-20)");
    // Quien se hace pasar por un trabajador recibe la misma respuesta, pero no se entrega
    // nada ni se abre solicitud (QA-03).
    let r = pedir(
        &app,
        Method::POST,
        entrada,
        Con::Nada,
        Some(escribir(ana, "Hola, soy Ana")),
    )
    .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    let r = pedir(&app, Method::GET, mensajes, Con::Bearer(&t_luis), None).await;
    assert_eq!(
        r.cuerpo["total"], 1,
        "no llega nada en nombre de un trabajador"
    );
    for (cuerpo, campo) in [
        (escribir(nueva, "  "), "cuerpo"),
        (escribir("sin-arroba", "Hola"), "email"),
    ] {
        let r = pedir(&app, Method::POST, entrada, Con::Nada, Some(cuerpo)).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["campo"], campo);
    }

    // --- La cola la ven y la resuelven los rangos superiores, no el resto.
    let r = pedir(&app, Method::GET, solicitudes, Con::Bearer(&t_ana), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{solicitudes}?estado=pendiente&buscar=prueba-api-nueva"),
        Con::Bearer(&t_jefa),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    assert_eq!(r.cuerpo["datos"][0]["origen"], "correo");
    assert!(r.cuerpo["datos"][0].get("texto").is_none());
    let solicitud = r.cuerpo["datos"][0]["id"].as_str().expect("id").to_string();
    let una = format!("{solicitudes}/{solicitud}");
    let r = pedir(&app, Method::GET, &una, Con::Bearer(&t_jefa), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["email"], nueva);
    assert_eq!(r.cuerpo["telefono"], "600111222");
    assert_eq!(r.cuerpo["destinatario_email"], luis);
    assert_eq!(r.cuerpo["texto"], "Buenos días, somos una empresa nueva.");
    assert_eq!(r.cuerpo["mensajes"].as_array().map(Vec::len), Some(1));
    assert_eq!(r.cuerpo["mensajes"][0]["autor"], "solicitante");
    let responder = format!("{una}/responder");
    let r = pedir(
        &app,
        Method::POST,
        &responder,
        Con::Bearer(&t_ana),
        Some(json!({ "texto": "Hola" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::POST,
        &responder,
        Con::Bearer(&t_jefa),
        Some(json!({ "texto": "Gracias. ¿Nos enviáis vuestro CIF?" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    // La respuesta también le llega por correo: sale del buzón de la jefa, con copia en
    // «enviados», y queda en la cola de salida por SMTP (RF-98).
    let enviados_a_nueva = format!("{mensajes}?carpeta=enviados&buscar=prueba-api-nueva");
    let r = pedir(
        &app,
        Method::GET,
        &enviados_a_nueva,
        Con::Bearer(&t_jefa),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1, "{}", r.cuerpo);
    assert_eq!(
        r.cuerpo["datos"][0]["asunto"],
        "Re: Queremos vender con vosotros"
    );
    let (en_cola,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM correo_salida WHERE JSON_CONTAINS(destinatarios, JSON_QUOTE(?))",
    )
    .bind(nueva)
    .fetch_one(&pool)
    .await
    .expect("cola de salida");
    assert_eq!(en_cola, 1);

    // --- Hasta que se acepta, nadie puede escribirle (RN-19).
    let r = pedir(
        &app,
        Method::POST,
        mensajes,
        Con::Bearer(&t_ana),
        Some(enviar(vec![nueva], "Hola.")),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);

    // --- Aceptar: da de alta al proveedor, que pasa a ser colaborador validado.
    let aprobar = format!("{una}/aprobar");
    let aprobacion = |tipo: &str, documento: &str| {
        json!({
            "tipo": tipo,
            "documento_fiscal": documento,
            "direccion": {
                "linea1": "Poligono de la Prueba, nave 9",
                "codigo_postal": "28001",
                "localidad": "Madrid",
                "provincia": "Madrid",
            },
            "motivo": "Encaja con el catálogo.",
        })
    };
    let r = pedir(
        &app,
        Method::POST,
        &aprobar,
        Con::Bearer(&t_ana),
        Some(aprobacion("proveedor", "00000000T")),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::POST,
        &aprobar,
        Con::Bearer(&t_jefa),
        Some(aprobacion("punto_recogida", "00000000T")),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::POST,
        &aprobar,
        Con::Bearer(&t_jefa),
        Some(aprobacion("proveedor", "00000000A")),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "documento_fiscal");
    let r = pedir(
        &app,
        Method::POST,
        &aprobar,
        Con::Bearer(&t_jefa),
        Some(aprobacion("proveedor", "A58818501")),
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::CONFLICT,
        "ese CIF ya es de otro proveedor"
    );
    let r = pedir(
        &app,
        Method::POST,
        &aprobar,
        Con::Bearer(&t_jefa),
        Some(aprobacion("proveedor", "00000000T")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["tipo"], "proveedor");
    assert!(
        r.cuerpo["codigo"]
            .as_str()
            .is_some_and(|c| c.starts_with("PRV-"))
    );
    let r = pedir(
        &app,
        Method::POST,
        &aprobar,
        Con::Bearer(&t_jefa),
        Some(aprobacion("proveedor", "00000000T")),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(&app, Method::GET, &una, Con::Bearer(&t_jefa), None).await;
    assert_eq!(r.cuerpo["estado"], "aprobada");
    assert_eq!(r.cuerpo["tipo"], "proveedor");
    assert_eq!(r.cuerpo["mensajes"].as_array().map(Vec::len), Some(3));
    assert_eq!(r.cuerpo["mensajes"][2]["autor"], "amason");
    // El aviso de que está aceptado también le llega por correo (RF-98).
    let r = pedir(
        &app,
        Method::GET,
        &enviados_a_nueva,
        Con::Bearer(&t_jefa),
        None,
    )
    .await;
    assert_eq!(r.cuerpo["total"], 2, "{}", r.cuerpo);

    // --- Ya validado: los trabajadores le escriben y su correo se entrega (RF-95, RF-96).
    let r = pedir(
        &app,
        Method::POST,
        mensajes,
        Con::Bearer(&t_ana),
        Some(enviar(vec![nueva], "Bienvenidos.")),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::POST,
        entrada,
        Con::Nada,
        Some(escribir(nueva, "Gracias por aceptarnos.")),
    )
    .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    let r = pedir(&app, Method::GET, mensajes, Con::Bearer(&t_luis), None).await;
    assert_eq!(r.cuerpo["total"], 2);
    assert_eq!(r.cuerpo["datos"][0]["de"]["correo"], nueva);
    assert_eq!(
        r.cuerpo["datos"][0]["de"]["nombre"],
        "Empresa de Prueba, S. L."
    );
    assert_eq!(r.cuerpo["datos"][0]["leido"], false);

    // --- Rechazar exige motivo; después, el remitente puede volver a solicitarlo.
    let otra = "prueba-api-otra@externo.example";
    let r = pedir(
        &app,
        Method::POST,
        entrada,
        Con::Nada,
        Some(escribir(otra, "Hola, queremos colaborar.")),
    )
    .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{solicitudes}?buscar=prueba-api-otra"),
        Con::Bearer(&token_root),
        None,
    )
    .await;
    assert_eq!(r.cuerpo["total"], 1);
    let rechazada = format!(
        "{solicitudes}/{}",
        r.cuerpo["datos"][0]["id"].as_str().expect("id")
    );
    let rechazar = format!("{rechazada}/rechazar");
    let r = pedir(
        &app,
        Method::POST,
        &rechazar,
        Con::Bearer(&t_jefa),
        Some(json!({ "motivo": "  " })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "motivo");
    let r = pedir(
        &app,
        Method::POST,
        &rechazar,
        Con::Bearer(&t_jefa),
        Some(json!({ "motivo": "No trabajamos ese sector." })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(&app, Method::GET, &rechazada, Con::Bearer(&t_jefa), None).await;
    assert_eq!(r.cuerpo["estado"], "rechazada");
    assert_eq!(r.cuerpo["motivo_resolucion"], "No trabajamos ese sector.");
    let r = pedir(
        &app,
        Method::GET,
        &format!("{mensajes}?carpeta=enviados&buscar=prueba-api-otra"),
        Con::Bearer(&t_jefa),
        None,
    )
    .await;
    assert_eq!(
        r.cuerpo["total"], 1,
        "el rechazo le llega por correo: {}",
        r.cuerpo
    );
    let r = pedir(
        &app,
        Method::POST,
        &format!("{rechazada}/responder"),
        Con::Bearer(&t_jefa),
        Some(json!({ "texto": "Otra cosa" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::POST,
        entrada,
        Con::Nada,
        Some(escribir(otra, "Insistimos.")),
    )
    .await;
    assert_eq!(r.status, StatusCode::ACCEPTED);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{solicitudes}?buscar=prueba-api-otra"),
        Con::Bearer(&t_jefa),
        None,
    )
    .await;
    assert_eq!(r.cuerpo["total"], 2);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{solicitudes}/abc"),
        Con::Bearer(&t_jefa),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    limpiar(&pool).await;
}
