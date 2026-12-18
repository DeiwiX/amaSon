//! Plan de pruebas · API y contrato (transversal), casos T-API-D (`pruebas/modulos/api-contrato.md`).
//!
//! Completa `qa_contrato_real.rs` (esquemas de los GET sin identificadores, paginación fuera de
//! rango, filtros, identificadores no válidos y `x-request-id`) y `qa_defectos_real.rs`
//! (QA-04, QA-06, QA-07 y QA-08, que cubren T-API-D10, D05, D06 y D02). Aquí van:
//!
//! - T-API-D01: cada ruta montada está en el contrato y cada operación del contrato está montada.
//! - T-API-D03: los detalles `GET …/{id}` cumplen su esquema con un dato real del listado.
//! - T-API-D04: los errores llevan el `detail` en castellano.
//! - T-API-D07: paginación coherente (total, páginas sin solapes, orden estable) y `orden`.
//! - T-API-D08: un cuerpo JSON mal formado o de otro tipo da 422 en castellano, nunca 500.
//! - T-API-D09: ningún importe del contrato es de coma flotante (ADR-0007).
//!
//! Requisitos: ADR-0003, ADR-0007, ADR-0010, RNF-01, RNF-05.
//! Los casos con BD solo se ejecutan si existe `AMASON_BD_URL_PRUEBAS`.

mod qa_comun;

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, resume_unwind};

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use futures_util::FutureExt;
use qa_comun::{Entorno, Respuesta, contrato, enviar};
use serde_json::{Value, json};
use tokio::sync::Mutex;

const TEMA: &str = "apicasos";

/// `raiz()` da de alta el primer superadministrador: los casos con BD van de uno en uno.
static TURNO: Mutex<()> = Mutex::const_new(());

async fn probar(caso: impl AsyncFnOnce(&Entorno)) {
    let _turno = TURNO.lock().await;
    let Some(e) = qa_comun::preparar(TEMA).await else {
        return;
    };
    let resultado = AssertUnwindSafe(caso(&e)).catch_unwind().await;
    e.limpiar().await;
    if let Err(error) = resultado {
        resume_unwind(error);
    }
}

/// Métodos HTTP que puede tener una operación del contrato.
const METODOS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

/// Operaciones del contrato: (método, ruta).
fn operaciones(contrato: &Value) -> Vec<(Method, String)> {
    let mut lista = Vec::new();
    for (ruta, ops) in contrato["paths"].as_object().expect("paths") {
        for metodo in METODOS {
            if ops.get(metodo).is_some() {
                let m = Method::from_bytes(metodo.to_uppercase().as_bytes()).expect("método");
                lista.push((m, ruta.clone()));
            }
        }
    }
    lista
}

/// Sustituye cada `{parametro}` de la ruta por `valor`.
fn concretar(ruta: &str, valor: &str) -> String {
    let mut salida = String::new();
    let mut dentro = false;
    for c in ruta.chars() {
        match c {
            '{' => {
                dentro = true;
                salida.push_str(valor);
            }
            '}' => dentro = false,
            _ if dentro => {}
            _ => salida.push(c),
        }
    }
    salida
}

/// Rutas montadas según el código: los prefijos de `rutas.rs` (`nest("/x", crate::m::rutas…)`)
/// más los `.route("…")` de cada fichero del módulo de la API.
fn rutas_montadas() -> BTreeSet<String> {
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let leer = |f: &str| std::fs::read_to_string(f).unwrap_or_default();
    let rutas_de = |texto: &str| -> Vec<String> {
        texto
            .split(".route(")
            .skip(1)
            .filter_map(|resto| resto.trim_start().strip_prefix('"'))
            .filter_map(|resto| resto.split('"').next())
            .map(str::to_string)
            .collect()
    };
    let principal = leer(&format!("{src}/rutas.rs"));
    let mut montadas: BTreeSet<String> = rutas_de(&principal)
        .into_iter()
        .map(|r| format!("/api/v1{r}"))
        .collect();
    for trozo in principal.split(".nest(").skip(1) {
        let Some(prefijo) = trozo
            .trim_start()
            .strip_prefix('"')
            .and_then(|r| r.split('"').next())
        else {
            continue;
        };
        // El módulo sale de `crate::<modulo>::` dentro de la misma llamada o, si se pasa una
        // variable (`.nest("/docs", docs)`), del propio prefijo.
        let sentencia = trozo.split(';').next().unwrap_or_default();
        let modulo = sentencia
            .split("crate::")
            .nth(1)
            .and_then(|r| r.split("::").next())
            .map(str::to_string)
            .unwrap_or_else(|| prefijo.trim_start_matches('/').replace('-', "_"));
        let mut ficheros = vec![format!("{src}/{modulo}.rs")];
        if let Ok(dir) = std::fs::read_dir(format!("{src}/{modulo}")) {
            ficheros.extend(dir.flatten().map(|f| f.path().display().to_string()));
        }
        // Rutas del mismo prefijo repartidas en otros ficheros (`envios_directos.rs`,
        // `docs_zonas.rs`…), que se juntan con `merge`.
        if let Ok(dir) = std::fs::read_dir(src) {
            ficheros.extend(
                dir.flatten()
                    .map(|f| f.path())
                    .filter(|f| {
                        f.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| n.starts_with(&format!("{modulo}_")))
                    })
                    .map(|f| f.display().to_string()),
            );
        }
        for fichero in ficheros {
            for r in rutas_de(&leer(&fichero)) {
                // `nest("/x", …)` con `.route("/", …)` responde en `/x`.
                let completa = format!("/api/v1{prefijo}{r}");
                montadas.insert(completa.trim_end_matches('/').to_string());
            }
        }
    }
    montadas
}

/// Palabras que delatan un texto en inglés en el `detail` de un error (RNF-01).
fn en_ingles(texto: &str) -> Option<&'static str> {
    let t = texto.to_lowercase();
    [
        "failed",
        "deserialize",
        "invalid",
        "expected",
        "missing",
        "unknown",
        "not found",
        "unauthorized",
        "forbidden",
        "content-type",
        " at line ",
        "column ",
    ]
    .into_iter()
    .find(|p| t.contains(p))
}

/// Revisa un error: problema RFC 9457, sin 5xx y con el `detail` en castellano.
fn revisar_error(r: &Respuesta, que: &str, errores: &mut Vec<String>) {
    if r.status.is_server_error() {
        errores.push(format!("{que}: {} {}", r.status, r.cuerpo));
        return;
    }
    if r.tipo() != "application/problem+json" {
        errores.push(format!(
            "{que}: {} con tipo «{}» {}",
            r.status,
            r.tipo(),
            r.cuerpo
        ));
        return;
    }
    let detalle = r.cuerpo["detail"].as_str().unwrap_or_default();
    if detalle.is_empty() {
        errores.push(format!("{que}: error sin «detail»: {}", r.cuerpo));
    } else if let Some(palabra) = en_ingles(detalle) {
        errores.push(format!(
            "{que}: «detail» en inglés («{palabra}»): {detalle}"
        ));
    }
}

/// Envía `cuerpo` tal cual, con el tipo indicado (o sin tipo).
async fn enviar_crudo(
    e: &Entorno,
    ruta: &str,
    token: &str,
    tipo: Option<&str>,
    cuerpo: &'static str,
) -> Respuesta {
    let mut peticion = Request::builder()
        .method(Method::POST)
        .uri(ruta)
        .header(header::HOST, "127.0.0.1:8080")
        .header(header::AUTHORIZATION, format!("Bearer {token}"));
    if let Some(t) = tipo {
        peticion = peticion.header(header::CONTENT_TYPE, t);
    }
    enviar(&e.app, peticion.body(Body::from(cuerpo)).expect("petición")).await
}

/// Siembra datos de varios módulos para que los listados tengan filas.
async fn sembrar(e: &Entorno, raiz: &str) {
    for (n, nombre) in ["Alfa API", "Beta API", "Gamma API"]
        .into_iter()
        .enumerate()
    {
        e.cliente(raiz, nombre, n as u32 + 1).await;
    }
    for nombre in ["ana", "bea", "carla"] {
        let correo = e.interno(nombre);
        e.alta(raiz, &correo, "interno", "VENTAS", Some("VENT"))
            .await;
    }
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/proveedores",
            Some(raiz),
            Some(json!({
                "razon_social": "Proveedor API QA, S. L.",
                "documento_fiscal": "A58818501",
                "email": e.externo("proveedor"),
                "telefono": "910000998",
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
    // Una solicitud (correo de un externo) y un mensaje interno.
    let ana = e.interno("ana");
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/correo/entrada",
            None,
            Some(json!({ "nombre": "Externa", "email": e.externo("solicita"), "para": ana, "cuerpo": "Hola" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "solicitud: {}", r.cuerpo);
    let t_ana = e.entrar(&ana).await;
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/correo/mensajes",
            Some(&t_ana),
            Some(json!({ "para": [e.interno("root")], "asunto": "API", "cuerpo": "Hola" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "mensaje: {}", r.cuerpo);
}

// --- T-API-D01 · Rutas del código ↔ contrato (ADR-0003) -------------------------------------

/// T-API-D01 (sin BD): toda ruta que el código monta está en `openapi.json` y toda ruta del
/// contrato la monta el código.
#[test]
fn adr0003_las_rutas_del_codigo_y_del_contrato_coinciden() {
    let contrato = contrato();
    let del_contrato: BTreeSet<String> = contrato["paths"]
        .as_object()
        .expect("paths")
        .keys()
        .map(|r| r.trim_end_matches('/').to_string())
        .collect();
    let montadas = rutas_montadas();
    assert!(
        montadas.len() > 100,
        "no se han encontrado las rutas del código ({}): ¿ha cambiado `rutas.rs`?",
        montadas.len()
    );
    let sin_contrato: Vec<_> = montadas.difference(&del_contrato).collect();
    let sin_montar: Vec<_> = del_contrato.difference(&montadas).collect();
    assert!(
        sin_contrato.is_empty() && sin_montar.is_empty(),
        "montadas y fuera del contrato: {sin_contrato:?}\nen el contrato y sin montar: {sin_montar:?}"
    );
}

/// T-API-D01 (con BD): cada operación del contrato (método y ruta) existe en el servidor. Sin
/// sesión y con identificadores de relleno, ninguna debe acabar en la respuesta de «ruta que no
/// existe» ni en un 405. De paso, T-API-D04: los errores que dan llevan el `detail` en castellano.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn adr0003_cada_operacion_del_contrato_esta_montada() {
    probar(async |e| {
        let contrato = contrato();
        let ruta_inexistente = e
            .pedir(Method::GET, "/api/v1/no-existe-de-verdad", None, None)
            .await;
        assert_eq!(ruta_inexistente.status, StatusCode::NOT_FOUND);
        let detalle_ruta = ruta_inexistente.cuerpo["detail"].clone();

        // Sin clave, el receptor de avisos de Logística responde 503 (ADR-0018).
        api::avisos_logistica::fijar_secreto(b"clave-de-avisos-de-prueba");
        let mut errores = Vec::new();
        let mut probadas = 0;
        for (metodo, ruta) in operaciones(&contrato) {
            // El canal WebSocket solo se abre con la cabecera de upgrade (`eventos_real.rs`).
            if ruta.ends_with("/eventos") {
                continue;
            }
            let concreta = concretar(&ruta, "1");
            let cuerpo = (metodo != Method::GET && metodo != Method::DELETE).then(|| json!({}));
            let r = e.pedir(metodo.clone(), &concreta, None, cuerpo).await;
            probadas += 1;
            let que = format!("{metodo} {ruta}");
            if r.status == StatusCode::METHOD_NOT_ALLOWED {
                errores.push(format!("{que}: 405, el método no está montado"));
            } else if r.status == StatusCode::NOT_FOUND && r.cuerpo["detail"] == detalle_ruta {
                errores.push(format!("{que}: 404 de ruta inexistente"));
            } else if !r.status.is_success() {
                revisar_error(&r, &que, &mut errores);
            }
        }
        assert!(probadas > 200, "solo {probadas} operaciones en el contrato");
        assert!(errores.is_empty(), "{}", errores.join("\n"));
    })
    .await;
}

// --- T-API-D03 · Detalles con datos reales -------------------------------------------------

/// T-API-D03: para cada detalle `GET <listado>/{id}`, se toma el primer elemento del listado y su
/// respuesta debe cumplir el esquema del contrato. `qa_contrato_real.rs` salta estas rutas porque
/// no siembra datos de todos los módulos; aquí se prueban las que tienen filas tras sembrar
/// clientes y usuarios, y se exige un mínimo para que la prueba no pase vacía.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn adr0003_los_detalles_cumplen_su_esquema_con_datos_reales() {
    probar(async |e| {
        let contrato = contrato();
        let raiz = e.raiz().await;
        sembrar(e, &raiz).await;

        let mut errores = Vec::new();
        let mut validados = Vec::new();
        let paths = contrato["paths"].as_object().expect("paths");
        for (ruta, ops) in paths {
            let Some(listado) = ruta.strip_suffix("/{id}") else {
                continue;
            };
            let (Some(detalle), Some(_)) = (ops.get("get"), paths.get(listado)) else {
                continue;
            };
            if listado.contains('{') || paths[listado].get("get").is_none() {
                continue;
            }
            let r = e
                .pedir(Method::GET, &format!("{listado}?tam=1"), Some(&raiz), None)
                .await;
            let Some(id) = r.cuerpo["datos"][0]["id"].as_str() else {
                continue;
            };
            let concreta = format!("{listado}/{id}");
            let r = e.pedir(Method::GET, &concreta, Some(&raiz), None).await;
            if r.status != StatusCode::OK {
                errores.push(format!("GET {concreta}: {} {}", r.status, r.cuerpo));
                continue;
            }
            let Some(esquema) = detalle["responses"]["200"]["content"]
                .as_object()
                .and_then(|c| c.values().next())
                .and_then(|c| c.get("schema"))
            else {
                errores.push(format!(
                    "GET {ruta}: el contrato no declara el esquema del 200"
                ));
                continue;
            };
            validar(
                &contrato,
                esquema,
                &r.cuerpo,
                &format!("GET {ruta}"),
                &mut errores,
            );
            validados.push(ruta.clone());
        }
        assert!(
            validados.len() >= 4,
            "solo se han podido validar {validados:?}: revisa la siembra"
        );
        assert!(errores.is_empty(), "{}", errores.join("\n"));
    })
    .await;
}

/// Validador mínimo de esquemas: `$ref`, `oneOf`, `allOf`, `type` (también en lista), `enum`,
/// `required`, `properties` e `items`. Un `$ref` que no existe es QA-08: aquí se da por bueno.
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
        if destino.is_null() {
            return;
        }
        return validar(contrato, destino, valor, ruta, errores);
    }
    if let Some(partes) = esquema.get("allOf").and_then(Value::as_array) {
        for parte in partes {
            validar(contrato, parte, valor, ruta, errores);
        }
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
    if let Some(valores) = esquema.get("enum").and_then(Value::as_array)
        && !valor.is_null()
        && !valores.contains(valor)
    {
        errores.push(format!("{ruta}: {valor} no está en {valores:?}"));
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

// --- T-API-D07 · Paginación ---------------------------------------------------------------

/// Listados del contrato (GET con `tam`) que no llevan parámetros en la ruta.
fn listados(contrato: &Value) -> Vec<String> {
    contrato["paths"]
        .as_object()
        .expect("paths")
        .iter()
        .filter(|(ruta, _)| !ruta.contains('{'))
        .filter(|(_, ops)| {
            ops["get"]["parameters"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|p| p["name"] == "tam")
        })
        .map(|(ruta, _)| ruta.clone())
        .collect()
}

/// T-API-D07: en todos los listados, `total` cuadra con las filas, las páginas de una fila
/// coinciden con la lista completa en el mismo orden (orden estable, sin solapes ni huecos) y
/// pedir una página más allá del final da 200 con `datos` vacío y el mismo `total`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn adr0010_la_paginacion_es_coherente_en_todos_los_listados() {
    probar(async |e| {
        let contrato = contrato();
        let raiz = e.raiz().await;
        sembrar(e, &raiz).await;

        let mut errores = Vec::new();
        let mut con_varias_filas = 0;
        for ruta in listados(&contrato) {
            // La auditoría apunta cada consulta (también estas): crece mientras se pagina.
            if ruta.ends_with("/ident/auditoria") {
                continue;
            }
            let sep = if ruta.contains('?') { '&' } else { '?' };
            let todo = e
                .pedir(Method::GET, &format!("{ruta}{sep}pagina=1&tam=200"), Some(&raiz), None)
                .await;
            if todo.status != StatusCode::OK {
                // Listados que piden un filtro obligatorio (calendario, destinatarios…): ya los
                // cubre `qa_contrato_real.rs`.
                continue;
            }
            let filas = todo.cuerpo["datos"].as_array().cloned().unwrap_or_default();
            let total = todo.cuerpo["total"].as_u64().unwrap_or(u64::MAX);
            if total < filas.len() as u64 || (total <= 200 && total != filas.len() as u64) {
                errores.push(format!("GET {ruta}: total {total} y {} filas", filas.len()));
                continue;
            }
            let n = filas.len().min(3);
            if n >= 2 {
                con_varias_filas += 1;
            }
            for pagina in 1..=n {
                let r = e
                    .pedir(
                        Method::GET,
                        &format!("{ruta}{sep}pagina={pagina}&tam=1"),
                        Some(&raiz),
                        None,
                    )
                    .await;
                let fila = &r.cuerpo["datos"][0];
                if r.cuerpo["total"] != todo.cuerpo["total"] {
                    errores.push(format!(
                        "GET {ruta} página {pagina}: total {} y antes {}",
                        r.cuerpo["total"], todo.cuerpo["total"]
                    ));
                }
                if r.cuerpo["datos"].as_array().map(Vec::len) != Some(1) || *fila != filas[pagina - 1]
                {
                    errores.push(format!(
                        "GET {ruta} página {pagina} de 1: no es la fila {pagina} de la lista completa"
                    ));
                }
            }
            let mas_alla = total.min(1_000_000) + 1;
            let r = e
                .pedir(
                    Method::GET,
                    &format!("{ruta}{sep}pagina={mas_alla}&tam=1"),
                    Some(&raiz),
                    None,
                )
                .await;
            if r.status != StatusCode::OK
                || r.cuerpo["datos"].as_array().map(Vec::len) != Some(0)
                || r.cuerpo["total"] != todo.cuerpo["total"]
            {
                errores.push(format!(
                    "GET {ruta}?pagina={mas_alla}: {} {}",
                    r.status, r.cuerpo
                ));
            }
        }
        assert!(
            con_varias_filas >= 3,
            "solo {con_varias_filas} listados con varias filas: revisa la siembra"
        );
        assert!(errores.is_empty(), "{}", errores.join("\n"));
    })
    .await;
}

/// T-API-D07 · ADR-0010 fija `?orden=campo,-otro` para los listados, pero ningún listado del
/// contrato declara el parámetro `orden` y el servidor lo ignora: no se puede ordenar una tabla
/// por columnas desde el servidor (RNF-01, usuarios de Excel).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "QA-17: los listados no admiten el parámetro `orden` de ADR-0010"]
async fn adr0010_los_listados_admiten_el_parametro_orden() {
    let contrato = contrato();
    let sin_orden: Vec<String> = listados(&contrato)
        .into_iter()
        .filter(|ruta| {
            !contrato["paths"][ruta]["get"]["parameters"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|p| p["name"] == "orden")
        })
        .collect();
    probar(async |e| {
        // Con datos, `orden=-nombre` debe invertir el orden de `orden=nombre`.
        let raiz = e.raiz().await;
        sembrar(e, &raiz).await;
        let nombres = async |orden: &str| -> Vec<Value> {
            let r = e
                .pedir(
                    Method::GET,
                    &format!(
                        "/api/v1/terceros/clientes?buscar={}&orden={orden}",
                        " API".replace(' ', "%20")
                    ),
                    Some(&raiz),
                    None,
                )
                .await;
            r.cuerpo["datos"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| c["nombre"].clone())
                .collect()
        };
        let subiendo = nombres("nombre").await;
        let mut bajando = nombres("-nombre").await;
        bajando.reverse();
        assert!(
            sin_orden.is_empty() && subiendo.len() >= 3 && subiendo == bajando,
            "{} listados sin `orden` (p. ej. {:?}); clientes con orden y con -orden: {subiendo:?} / {bajando:?}",
            sin_orden.len(),
            sin_orden.iter().take(5).collect::<Vec<_>>()
        );
    })
    .await;
}

// --- T-API-D08 · Cuerpos JSON no válidos ----------------------------------------------------

/// T-API-D08: en las altas de varios módulos, un cuerpo JSON mal formado, de otro tipo o con
/// campos de tipo equivocado da 422 (ADR-0010: «422 dato no válido») con el `detail` en
/// castellano, nunca 500 ni texto interno de la librería.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn adr0010_un_cuerpo_json_no_valido_da_422_en_castellano() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let mut errores = Vec::new();
        for ruta in [
            "/api/v1/terceros/clientes",
            "/api/v1/terceros/proveedores",
            "/api/v1/ident/usuarios",
            "/api/v1/catalogo/articulos",
            "/api/v1/pedidos/pedidos",
            "/api/v1/flota/vehiculos",
            "/api/v1/ident/sesion",
            "/api/v1/correo/entrada",
        ] {
            for (tipo, cuerpo, que) in [
                (Some("application/json"), "{", "JSON cortado"),
                (
                    Some("application/json"),
                    "{\"a\": }",
                    "JSON con error de sintaxis",
                ),
                (
                    Some("application/json"),
                    "\"texto\"",
                    "texto en lugar de objeto",
                ),
                (
                    Some("application/json"),
                    "{\"razon_social\": 5, \"email\": []}",
                    "tipos equivocados",
                ),
                (Some("text/plain"), "{}", "tipo de contenido text/plain"),
                (None, "{}", "sin tipo de contenido"),
            ] {
                let r = enviar_crudo(e, ruta, &raiz, tipo, cuerpo).await;
                let que = format!("POST {ruta} ({que})");
                if r.status != StatusCode::UNPROCESSABLE_ENTITY {
                    errores.push(format!("{que}: {} (se esperaba 422)", r.status));
                }
                if r.cuerpo["codigo"] != "cuerpo_no_valido" {
                    errores.push(format!(
                        "{que}: código de problema inesperado: {}",
                        r.cuerpo
                    ));
                }
                revisar_error(&r, &que, &mut errores);
            }
        }
        for (ruta, cuerpo, campo, detalle) in [
            (
                "/api/v1/ident/sesion",
                "{}",
                "correo",
                "Falta el campo «correo»",
            ),
            (
                "/api/v1/terceros/clientes",
                r#"{"tipo":"empresa","nombre":"Cliente","email":[]}"#,
                "email",
                "El campo «email» no tiene el tipo esperado",
            ),
        ] {
            let r = enviar_crudo(e, ruta, &raiz, Some("application/json"), cuerpo).await;
            if r.status != StatusCode::UNPROCESSABLE_ENTITY
                || r.cuerpo["codigo"] != "cuerpo_no_valido"
                || r.cuerpo["campo"] != campo
                || r.cuerpo["detail"] != detalle
            {
                errores.push(format!("POST {ruta} ({cuerpo}): {} {}", r.status, r.cuerpo));
            }
            revisar_error(&r, ruta, &mut errores);
        }
        assert!(errores.is_empty(), "{}", errores.join("\n"));
    })
    .await;
}

/// T-API-D08 (lo que sí se cumple hoy): ningún cuerpo no válido provoca un 500 ni deja ver texto
/// interno del servidor (SQL, ficheros de código), y todos son problemas RFC 9457.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn adr0010_un_cuerpo_json_no_valido_nunca_da_500() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let mut errores = Vec::new();
        for ruta in [
            "/api/v1/terceros/clientes",
            "/api/v1/ident/usuarios",
            "/api/v1/catalogo/articulos",
            "/api/v1/pedidos/pedidos",
        ] {
            for (tipo, cuerpo) in [
                (Some("application/json"), "{"),
                (Some("application/json"), "[1, 2]"),
                (Some("application/json"), "{\"razon_social\": 5}"),
                (Some("application/json"), "{\"a\": \"\\u0000\"}"),
                (None, "{}"),
            ] {
                let r = enviar_crudo(e, ruta, &raiz, tipo, cuerpo).await;
                let que = format!("POST {ruta} {cuerpo}");
                if r.status.is_success() || r.status.is_server_error() {
                    errores.push(format!("{que}: {} {}", r.status, r.cuerpo));
                }
                if r.tipo() != "application/problem+json" {
                    errores.push(format!("{que}: tipo «{}»", r.tipo()));
                }
                let texto = r.cuerpo.to_string().to_lowercase();
                for fuga in ["sqlx", "mysql", "mariadb", "panicked", ".rs:", "select "] {
                    if texto.contains(fuga) {
                        errores.push(format!("{que}: deja ver «{fuga}»"));
                    }
                }
            }
        }
        assert!(errores.is_empty(), "{}", errores.join("\n"));
    })
    .await;
}

// --- T-API-D09 · Importes (ADR-0007) --------------------------------------------------------

/// T-API-D09 (sin BD): ningún importe del contrato es de coma flotante. Los importes van en
/// céntimos enteros con su moneda (`ImporteApi`). Los porcentajes (`porcentaje`, `*_pct`), las
/// coordenadas y las medidas físicas sí pueden ser decimales.
#[test]
fn adr0007_ningun_importe_del_contrato_es_de_coma_flotante() {
    let contrato = contrato();
    let importe = &contrato["components"]["schemas"]["ImporteApi"];
    assert_eq!(importe["properties"]["centimos"]["type"], "integer");
    assert_eq!(importe["properties"]["moneda"]["type"], "string");

    let es_dinero = |campo: &str| {
        let campo = campo.to_lowercase();
        let porcentaje = campo.contains("porcentaje") || campo.ends_with("_pct");
        !porcentaje
            && [
                "importe",
                "precio",
                "total",
                "coste",
                "cobrado",
                "pendiente",
                "saldo",
                "centimos",
                "base",
                "cuota",
                "pago",
                "cobro",
            ]
            .iter()
            .any(|p| campo.contains(p))
    };
    let mut flotantes = Vec::new();
    for (nombre, esquema) in contrato["components"]["schemas"]
        .as_object()
        .expect("schemas")
    {
        for (campo, prop) in esquema["properties"].as_object().into_iter().flatten() {
            let tipo = &prop["type"];
            let es_number = tipo == "number"
                || tipo
                    .as_array()
                    .is_some_and(|t| t.iter().any(|x| x == "number"));
            if es_number && es_dinero(campo) {
                flotantes.push(format!("{nombre}.{campo}"));
            }
        }
    }
    assert!(
        flotantes.is_empty(),
        "importes en coma flotante: {flotantes:?}"
    );
}
