//! QA · La API cumple su contrato, contra una MariaDB real.
//!
//! Comprueba que las respuestas siguen los esquemas de `openapi/openapi.json` y las convenciones
//! de ADR-0010: errores RFC 9457 sin detalles internos, paginación con sus límites, filtros con
//! caracteres especiales, identificadores no válidos y `x-request-id`.
//! Requisitos: RF-114, RNF-05, ADR-0003 y ADR-0010.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`.

mod qa_comun;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use qa_comun::{Respuesta, contrato, enviar, preparar};
use serde_json::{Value, json};

/// Valida `valor` contra un esquema del contrato. Cubre lo que usa `openapi.json`: `$ref`,
/// `type` (también en lista, para `null`), `required`, `properties`, `items`, `enum` y `oneOf`.
/// Devuelve los errores encontrados, con la ruta del dato.
fn validar(
    contrato: &Value,
    esquema: &Value,
    valor: &Value,
    ruta: &str,
    errores: &mut Vec<String>,
) {
    if let Some(referencia) = esquema.get("$ref").and_then(Value::as_str) {
        let nombre = referencia.rsplit('/').next().unwrap_or_default();
        let destino = &contrato["components"]["schemas"][nombre];
        return validar(contrato, destino, valor, ruta, errores);
    }
    if let Some(opciones) = esquema.get("oneOf").and_then(Value::as_array) {
        let vale = opciones.iter().any(|o| {
            let mut e = Vec::new();
            validar(contrato, o, valor, ruta, &mut e);
            e.is_empty()
        });
        if !vale {
            errores.push(format!(
                "{ruta}: no encaja en ninguna opción de oneOf: {valor}"
            ));
        }
        return;
    }
    if let Some(tipo) = esquema.get("type") {
        let tipos: Vec<&str> = match tipo {
            Value::String(t) => vec![t.as_str()],
            Value::Array(ts) => ts.iter().filter_map(Value::as_str).collect(),
            _ => vec![],
        };
        let encaja = tipos.iter().any(|t| match *t {
            "null" => valor.is_null(),
            "string" => valor.is_string(),
            "integer" => valor.is_i64() || valor.is_u64(),
            "number" => valor.is_number(),
            "boolean" => valor.is_boolean(),
            "array" => valor.is_array(),
            "object" => valor.is_object(),
            _ => true,
        });
        if !encaja {
            errores.push(format!("{ruta}: se esperaba {tipos:?} y llega {valor}"));
            return;
        }
    }
    if let Some(valores) = esquema.get("enum").and_then(Value::as_array) {
        if !valor.is_null() && !valores.contains(valor) {
            errores.push(format!("{ruta}: {valor} no está en {valores:?}"));
        }
    }
    if let Some(objeto) = valor.as_object() {
        for campo in esquema["required"].as_array().into_iter().flatten() {
            let campo = campo.as_str().unwrap_or_default();
            if !objeto.contains_key(campo) {
                errores.push(format!("{ruta}: falta el campo obligatorio «{campo}»"));
            }
        }
        if let Some(propiedades) = esquema.get("properties").and_then(Value::as_object) {
            for (campo, sub) in propiedades {
                if let Some(v) = objeto.get(campo) {
                    validar(contrato, sub, v, &format!("{ruta}.{campo}"), errores);
                }
            }
        }
    }
    if let (Some(lista), Some(items)) = (valor.as_array(), esquema.get("items")) {
        for (i, v) in lista.iter().enumerate() {
            validar(contrato, items, v, &format!("{ruta}[{i}]"), errores);
        }
    }
}

/// Esquema de la respuesta de una operación para un código HTTP, si el contrato lo declara.
fn esquema_respuesta(operacion: &Value, status: StatusCode) -> Option<&Value> {
    operacion["responses"][status.as_str()]["content"]
        .as_object()?
        .values()
        .next()?
        .get("schema")
}

/// true si el 200 de la operación es un fichero (`application/octet-stream`).
/// La API para empresas (RF-147) entra con `X-Api-Key`, no con sesión: se prueba de principio a
/// fin en `envios_api_empresas_real.rs`.
fn usa_clave_api(operacion: &Value) -> bool {
    operacion["security"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|s| s.get("clave_api").is_some())
}

fn es_binaria(operacion: &Value) -> bool {
    operacion["responses"]["200"]["content"]
        .get("application/octet-stream")
        .is_some()
}

/// Comprueba que un error es un problema RFC 9457 válido y sin detalles internos.
fn revisar_error(contrato: &Value, r: &Respuesta, que: &str, errores: &mut Vec<String>) {
    if r.tipo() != "application/problem+json" {
        errores.push(format!(
            "{que}: {} con tipo «{}»: {}",
            r.status,
            r.tipo(),
            r.cuerpo
        ));
        return;
    }
    let problema = json!({ "$ref": "#/components/schemas/Problema" });
    validar(contrato, &problema, &r.cuerpo, que, errores);
    if r.cuerpo["status"] != r.status.as_u16() {
        errores.push(format!(
            "{que}: «status» {} y HTTP {}",
            r.cuerpo["status"], r.status
        ));
    }
    let texto = r.cuerpo.to_string().to_lowercase();
    for fuga in [
        "sqlx", "mysql", "mariadb", "syntax", "panicked", ".rs:", "select ", "insert ",
    ] {
        if texto.contains(fuga) {
            errores.push(format!("{que}: el error deja ver «{fuga}»: {}", r.cuerpo));
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn la_api_cumple_su_contrato() {
    let Some(e) = preparar("contrato").await else {
        return;
    };
    let contrato = contrato();
    let mut errores = Vec::new();

    // Datos de partida: un trabajador, dos clientes, un proveedor, una solicitud y un correo.
    let raiz = e.raiz().await;
    let ana = e.interno("ana");
    e.alta(&raiz, &ana, "interno", "VENTAS", Some("VENT")).await;
    let t_ana = e.entrar(&ana).await;
    let cliente = e.cliente(&raiz, "Alfa Contrato", 1).await;
    e.cliente(&raiz, "Beta Contrato", 2).await;
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/proveedores",
            Some(&raiz),
            Some(json!({
                "razon_social": "Proveedor Contrato QA, S. L.",
                "documento_fiscal": "A58818501",
                "email": e.externo("proveedor"),
                "telefono": "910000999",
                "direccion": {
                    "linea1": "Calle QA proveedor",
                    "codigo_postal": "28001",
                    "localidad": "Madrid",
                    "provincia": "Madrid",
                },
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "proveedor: {}", r.cuerpo);
    let proveedor = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/correo/entrada",
            None,
            Some(json!({ "nombre": "Externa", "email": e.externo("solicita"), "para": ana, "cuerpo": "Hola" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/terceros/solicitudes?buscar={}solicita", e.prefijo),
            Some(&raiz),
            None,
        )
        .await;
    let solicitud = r.cuerpo["datos"][0]["id"]
        .as_str()
        .expect("solicitud")
        .to_string();
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/correo/mensajes",
            Some(&t_ana),
            Some(json!({ "para": [e.interno("root")], "asunto": "Contrato", "cuerpo": "Hola" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let r = e
        .pedir(Method::GET, "/api/v1/correo/mensajes", Some(&raiz), None)
        .await;
    let mensaje = r.cuerpo["datos"][0]["id"]
        .as_str()
        .expect("mensaje")
        .to_string();

    // --- 1. Cada GET del contrato responde 200 con el esquema declarado.
    for (ruta, operaciones) in contrato["paths"].as_object().expect("paths") {
        let Some(operacion) = operaciones.get("get") else {
            continue;
        };
        if usa_clave_api(operacion) {
            continue;
        }
        // El canal WebSocket (`/eventos`, 101) no responde 200 a un GET normal: se prueba de
        // principio a fin en `eventos_real.rs`.
        if operacion["responses"].get("101").is_some() {
            continue;
        }
        let concreta = ruta
            .replace("/clientes/{id}", &format!("/clientes/{cliente}"))
            .replace("/proveedores/{id}", &format!("/proveedores/{proveedor}"))
            .replace("/solicitudes/{id}", &format!("/solicitudes/{solicitud}"))
            .replace("/mensajes/{id}", &format!("/mensajes/{mensaje}"))
            .replace("{codigo}", "VENTAS");
        let concreta = if ruta.ends_with("/destinatarios") {
            format!("{concreta}?buscar=ana")
        } else if ruta.ends_with("/docs/privilegios") {
            // Pide una cuenta o un rol (hoja del cliente, bloque 3).
            format!("{concreta}?rol=VENTAS")
        } else if ruta.ends_with("/rrhh/calendario") {
            let hoy = chrono::Utc::now().date_naive();
            format!(
                "{concreta}?desde={hoy}&hasta={}",
                hoy + chrono::Days::new(30)
            )
        } else {
            concreta
        };
        // Las rutas de los módulos que llegaron después de esta prueba (docs, notif, puntos,
        // contenidos, catálogo, pedidos y almacén) llevan identificadores de datos que aquí no se
        // siembran: solo se comprueban con identificadores no válidos (apartado 4). Pendiente:
        // sembrar un dato de cada una y quitar este salto.
        if concreta.contains('{') {
            continue;
        }
        let r = e.pedir(Method::GET, &concreta, Some(&raiz), None).await;
        // «Mi punto» (y sus paquetes) de quien no es un comercio, y «Mi ficha», «Mi vehículo», «Mis rutas» y «Mi ruta» de
        // quien no tiene ficha de empleado, y «Mi zona» de documentos de quien no tiene ficha de cliente,
        // no existen: 404 en formato de problema.
        if (ruta.ends_with("/mi-punto")
            || ruta.ends_with("/mi-punto/paquetes")
            || ruta.ends_with("/mi-ficha")
            || ruta.ends_with("/mi-vehiculo")
            || ruta.ends_with("/mis-rutas")
            || ruta.ends_with("/mi-ruta")
            || ruta.ends_with("/mi-zona"))
            && r.status == StatusCode::NOT_FOUND
        {
            revisar_error(&contrato, &r, &format!("GET {ruta}"), &mut errores);
            continue;
        }
        if r.status != StatusCode::OK {
            errores.push(format!("GET {concreta}: {} {}", r.status, r.cuerpo));
            continue;
        }
        match esquema_respuesta(operacion, StatusCode::OK) {
            Some(esquema) => validar(
                &contrato,
                esquema,
                &r.cuerpo,
                &format!("GET {ruta}"),
                &mut errores,
            ),
            // Un fichero (el instalador de escritorio, ADR-0019) no tiene esquema JSON: basta
            // con que el contrato declare su tipo y la respuesta lo traiga.
            None if es_binaria(operacion) => {
                if r.tipo() != "application/octet-stream" {
                    errores.push(format!(
                        "GET {ruta}: se esperaba un fichero y llega «{}»",
                        r.tipo()
                    ));
                }
            }
            None => errores.push(format!(
                "GET {ruta}: el contrato no declara el esquema del 200"
            )),
        }
    }

    // --- 2. Paginación (ADR-0010): `tam` entre 1 y 200, `pagina` desde 1; si no, 422 con el
    //        campo. Las páginas llevan `datos`, `pagina`, `tam` y `total`.
    for (ruta, operaciones) in contrato["paths"].as_object().expect("paths") {
        let Some(operacion) = operaciones.get("get") else {
            continue;
        };
        if usa_clave_api(operacion) {
            continue;
        }
        let parametros: Vec<&str> = operacion["parameters"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| p["name"].as_str())
            .collect();
        if !parametros.contains(&"tam") {
            continue;
        }
        let base = ruta.replace("{codigo}", "VENTAS");
        if base.contains('{') {
            continue;
        }
        let r = e
            .pedir(
                Method::GET,
                &format!("{base}?pagina=1&tam=200"),
                Some(&raiz),
                None,
            )
            .await;
        if r.status != StatusCode::OK {
            errores.push(format!("GET {base}?tam=200: {} {}", r.status, r.cuerpo));
        } else {
            for campo in ["datos", "pagina", "tam", "total"] {
                if r.cuerpo.get(campo).is_none() {
                    errores.push(format!("GET {base}: la página no trae «{campo}»"));
                }
            }
            if r.cuerpo["tam"] != 200 {
                errores.push(format!(
                    "GET {base}?tam=200 devuelve tam {}",
                    r.cuerpo["tam"]
                ));
            }
        }
        // Los valores mal formados y fuera de rango devuelven 422 con el campo.
        for (consulta, campo) in [
            ("tam=-1", "tam"),
            ("tam=abc", "tam"),
            ("pagina=-1", "pagina"),
            ("tam=0", "tam"),
            ("tam=201", "tam"),
            ("pagina=0", "pagina"),
        ] {
            let que = format!("GET {base}?{consulta}");
            let r = e
                .pedir(
                    Method::GET,
                    &format!("{base}?{consulta}"),
                    Some(&raiz),
                    None,
                )
                .await;
            if r.status != StatusCode::UNPROCESSABLE_ENTITY {
                errores.push(format!(
                    "{que}: {} (se esperaba 422) {}",
                    r.status, r.cuerpo
                ));
            } else if r.cuerpo["campo"] != campo {
                errores.push(format!(
                    "{que}: campo {} (se esperaba «{campo}»)",
                    r.cuerpo["campo"]
                ));
            }
            revisar_error(&contrato, &r, &que, &mut errores);
        }
    }

    // --- 3. Filtros con caracteres especiales (RF-114): nunca 500, y `%` o `_` no funcionan
    //        como comodines de SQL.
    for (ruta, operaciones) in contrato["paths"].as_object().expect("paths") {
        let Some(operacion) = operaciones.get("get") else {
            continue;
        };
        if usa_clave_api(operacion) {
            continue;
        }
        let con_buscar = operacion["parameters"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|p| p["name"] == "buscar");
        if !con_buscar {
            continue;
        }
        for texto in [
            "%25",
            "_",
            "%27",
            "%5C",
            "%22%3B--",
            "%C3%B1%F0%9F%9A%9A",
            "%00",
        ] {
            let que = format!("GET {ruta}?buscar={texto}");
            let r = e
                .pedir(
                    Method::GET,
                    &format!("{ruta}?buscar={texto}"),
                    Some(&raiz),
                    None,
                )
                .await;
            if r.status.is_server_error() {
                errores.push(format!("{que}: {} {}", r.status, r.cuerpo));
            } else if !r.status.is_success() {
                revisar_error(&contrato, &r, &que, &mut errores);
            }
        }
    }
    for comodin in ["%25", "_", "%25Contrato"] {
        let r = e
            .pedir(
                Method::GET,
                &format!("/api/v1/terceros/clientes?buscar={comodin}"),
                Some(&raiz),
                None,
            )
            .await;
        if r.cuerpo["total"] != 0 {
            errores.push(format!(
                "GET /terceros/clientes?buscar={comodin}: el comodín encuentra {} clientes",
                r.cuerpo["total"]
            ));
        }
    }
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/terceros/clientes?buscar=Alfa%20Contrato",
            Some(&raiz),
            None,
        )
        .await;
    assert_eq!(
        r.cuerpo["total"], 1,
        "la búsqueda normal falla: {}",
        r.cuerpo
    );

    // --- 4. Identificadores no válidos en la ruta: 404 o 422 en formato de problema, nunca 500.
    for (ruta, operaciones) in contrato["paths"].as_object().expect("paths") {
        if !ruta.contains("{id}")
            || !operaciones
                .as_object()
                .is_some_and(|o| o.contains_key("get"))
            || usa_clave_api(&operaciones["get"])
        {
            continue;
        }
        for malo in [
            "abc",
            "-1",
            "0",
            "99999999999999999999",
            "1%20OR%201%3D1",
            "1.5",
        ] {
            let concreta = ruta.replace("{id}", malo);
            let r = e.pedir(Method::GET, &concreta, Some(&raiz), None).await;
            let que = format!("GET {concreta}");
            if !matches!(
                r.status,
                StatusCode::NOT_FOUND | StatusCode::UNPROCESSABLE_ENTITY
            ) {
                errores.push(format!(
                    "{que}: {} (se esperaba 404 o 422) {}",
                    r.status, r.cuerpo
                ));
            }
            revisar_error(&contrato, &r, &que, &mut errores);
        }
    }

    // --- 5. Otros errores habituales también son problemas RFC 9457.
    for (metodo, ruta, token, cuerpo, esperado) in [
        (
            Method::GET,
            "/api/v1/no-existe",
            None,
            None,
            StatusCode::NOT_FOUND,
        ),
        (
            Method::GET,
            "/api/v1/ident/usuarios",
            None,
            None,
            StatusCode::UNAUTHORIZED,
        ),
        (
            Method::PUT,
            "/api/v1/ident/usuarios",
            None,
            None,
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (
            Method::GET,
            "/api/v1/ident/parametros",
            Some(t_ana.as_str()),
            None,
            StatusCode::FORBIDDEN,
        ),
        (
            Method::POST,
            "/api/v1/terceros/clientes",
            Some(raiz.as_str()),
            Some(json!({})),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            Method::POST,
            "/api/v1/terceros/clientes",
            Some(raiz.as_str()),
            Some(json!([1, 2])),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
    ] {
        let que = format!("{metodo} {ruta}");
        let r = e.pedir(metodo, ruta, token, cuerpo).await;
        if r.status != esperado {
            errores.push(format!("{que}: {} (se esperaba {esperado})", r.status));
        }
        revisar_error(&contrato, &r, &que, &mut errores);
    }

    // --- 6. Cada respuesta lleva `x-request-id`; si el cliente manda uno, se respeta.
    let r = e.pedir(Method::GET, "/api/v1/modulos", None, None).await;
    if r.cabeceras.get("x-request-id").is_none() {
        errores.push("GET /modulos sin x-request-id".into());
    }
    let peticion = Request::builder()
        .uri("/api/v1/modulos")
        .header("x-request-id", "qa-traza-123")
        .body(Body::empty())
        .expect("petición");
    let r = enviar(&e.app, peticion).await;
    if r.cabeceras
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        != Some("qa-traza-123")
    {
        errores.push(format!(
            "x-request-id del cliente no se respeta: {:?}",
            r.cabeceras.get("x-request-id")
        ));
    }

    e.limpiar().await;
    assert!(
        errores.is_empty(),
        "incumplimientos del contrato:\n{}",
        errores.join("\n")
    );
}
