//! Gestión documental por HTTP contra MariaDB (AMASON_BD_URL_PRUEBAS).
//!
//! Los vínculos a registros inexistentes se admiten (antes QA-55, ahora observación por decisión
//! de Carlos, 20 dic 2026): docs no lee tablas de otros módulos (ADR-0004).
//!
//! El catálogo es anterior a RF-149 y a PI-96 y se ajusta a ellos (observaciones del informe de QA):
//! una rama sin privilegio se oculta con 404 en lugar de 403, el jefe necesita privilegio en una
//! rama ajena, se admite cualquier formato de fichero y los archivos de RR. HH. (sin carpeta) se
//! consultan desde la ficha del empleado, no desde la API de docs.

mod qa_comun;

use std::panic::{AssertUnwindSafe, resume_unwind};

use axum::body::{Body, Bytes, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use docs::almacen::Almacen;
use futures_util::FutureExt;
use qa_comun::{Entorno, Respuesta};
use serde_json::{Value, json};
use tower::ServiceExt;

const PREFIJO: &str = "prueba-docs-api-";
const CARPETAS: &str = "/api/v1/docs/carpetas";
const DOCUMENTOS: &str = "/api/v1/docs/documentos";
const PAPELERA: &str = "/api/v1/docs/papelera";
const EMPLEADOS: &str = "/api/v1/rrhh/empleados";
const FLOTA: &str = "/api/v1/flota";
const MATRICULA_FICTICIA: &str = "QADOCS137";
const PDF: &[u8] = b"%PDF-1.4\nDocumento ficticio";
static TURNO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
const DESPUES_FALLO_VERSION: &str = "DROP TRIGGER IF EXISTS prueba_docs_api_version_fallida";

async fn limpiar(e: &Entorno) {
    let patron = format!("{PREFIJO}%");
    let direcciones: Vec<u64> = sqlx::query_scalar(
        "SELECT d.direccion_id FROM terceros_cliente_direccion d \
         JOIN terceros_cliente c ON c.id = d.cliente_id WHERE c.email LIKE ?",
    )
    .bind(&patron)
    .fetch_all(&e.pool)
    .await
    .expect("direcciones de clientes ficticios");
    for sql in [
        "DELETE m FROM flota_mantenimiento m JOIN flota_vehiculo v ON v.id = m.vehiculo_id \
         WHERE v.matricula = ?",
        "DELETE FROM flota_vehiculo WHERE matricula = ?",
    ] {
        sqlx::query(sql)
            .bind(MATRICULA_FICTICIA)
            .execute(&e.pool)
            .await
            .expect("limpieza del vehículo ficticio");
    }
    for sql in [
        "DELETE FROM flota_taller WHERE nombre LIKE ?",
        "DELETE rd FROM rrhh_documento rd JOIN rrhh_empleado em ON em.id = rd.empleado_id \
         WHERE em.email_corporativo LIKE ?",
        "DELETE FROM rrhh_empleado WHERE email_corporativo LIKE ?",
        "DELETE FROM terceros_direccion WHERE linea1 LIKE ?",
        "DELETE FROM docs_documento WHERE nombre LIKE ?",
        "DELETE a FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
         WHERE u.login LIKE ?",
    ] {
        sqlx::query(sql)
            .bind(&patron)
            .execute(&e.pool)
            .await
            .expect("limpieza");
    }
    // Disparador que T-DOCS-F02 pone para que falle la versión; si la prueba se cae, se quita aquí.
    sqlx::query(DESPUES_FALLO_VERSION)
        .execute(&e.pool)
        .await
        .expect("quita el disparador de la prueba");
    loop {
        let n = sqlx::query(
            "DELETE c FROM docs_carpeta c \
             LEFT JOIN docs_carpeta hija ON hija.carpeta_padre_id = c.id \
             WHERE c.nombre LIKE ? AND hija.id IS NULL",
        )
        .bind(&patron)
        .execute(&e.pool)
        .await
        .expect("limpia carpetas vacías")
        .rows_affected();
        if n == 0 {
            break;
        }
    }
    e.limpiar().await;
    for id in direcciones {
        sqlx::query("DELETE FROM terceros_direccion WHERE id = ?")
            .bind(id)
            .execute(&e.pool)
            .await
            .expect("limpieza de dirección de cliente");
    }
    let almacen = api::docs::almacen();
    let raiz = almacen.raiz();
    let borrado = if raiz.is_file() {
        std::fs::remove_file(raiz)
    } else {
        std::fs::remove_dir_all(raiz)
    };
    match borrado {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => panic!("limpieza del almacén: {e}"),
    }
}

async fn probar(caso: impl AsyncFnOnce(&Entorno)) {
    let _turno = TURNO.lock().await;
    // El OnceLock es propio de este binario de pruebas.
    let ruta = std::env::temp_dir().join(format!("{PREFIJO}{}", std::process::id()));
    api::docs::fijar_almacen(Almacen::new(&ruta));
    assert_eq!(api::docs::almacen().raiz(), ruta.as_path());
    let Some(mut e) = qa_comun::preparar("docs-casos").await else {
        return;
    };
    e.prefijo = PREFIJO.into();
    limpiar(&e).await;
    let resultado = AssertUnwindSafe(caso(&e)).catch_unwind().await;
    limpiar(&e).await;
    if let Err(fallo) = resultado {
        resume_unwind(fallo);
    }
}

async fn sesion(
    e: &Entorno,
    raiz: &str,
    nombre: &str,
    rol: &str,
    departamento: Option<&str>,
) -> (String, String) {
    let correo = e.interno(nombre);
    let id = e.alta(raiz, &correo, "interno", rol, departamento).await;
    (id, e.entrar(&correo).await)
}

fn problema(r: &Respuesta, estado: StatusCode, codigo: &str, campo: Option<&str>) {
    assert_eq!(r.status, estado, "{}", r.cuerpo);
    assert_eq!(r.tipo(), "application/problem+json");
    assert_eq!(r.cuerpo["status"], estado.as_u16());
    assert_eq!(r.cuerpo["codigo"], codigo);
    assert_eq!(
        r.cuerpo["type"],
        format!("https://amason.local/problemas/{codigo}")
    );
    for texto in ["title", "detail"] {
        assert!(r.cuerpo[texto].as_str().is_some_and(|s| !s.is_empty()));
    }
    if let Some(campo) = campo {
        assert_eq!(r.cuerpo["campo"], campo);
    }
}

fn id(fila: &Value) -> &str {
    fila["id"].as_str().expect("identificador")
}

fn numero(id: &str) -> u64 {
    id.parse().expect("identificador numérico")
}

fn elementos(datos: &Value) -> &[Value] {
    datos.as_array().expect("lista")
}

async fn exito(
    e: &Entorno,
    metodo: Method,
    ruta: &str,
    token: &str,
    cuerpo: Option<Value>,
    estado: StatusCode,
) -> Value {
    let r = e.pedir(metodo, ruta, Some(token), cuerpo).await;
    assert_eq!(r.status, estado, "{ruta}: {}", r.cuerpo);
    r.cuerpo
}

fn binario(
    metodo: Method,
    ruta: &str,
    token: Option<&str>,
    tipo: &str,
    cuerpo: Body,
) -> Request<Body> {
    let mut p = Request::builder()
        .method(metodo)
        .uri(ruta)
        .header(header::HOST, "127.0.0.1:8080")
        .header(header::CONTENT_TYPE, tipo);
    if let Some(token) = token {
        p = p.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    p.body(cuerpo).expect("petición binaria")
}

async fn bytes(e: &Entorno, ruta: &str, token: &str) -> (StatusCode, Bytes) {
    let p = binario(
        Method::GET,
        ruta,
        Some(token),
        "application/octet-stream",
        Body::empty(),
    );
    let r = e.app.clone().oneshot(p).await.expect("descarga");
    let estado = r.status();
    (
        estado,
        to_bytes(r.into_body(), 1 << 20).await.expect("bytes"),
    )
}

async fn carpeta(e: &Entorno, token: &str, nombre: &str, departamento: &str) -> String {
    let r = exito(
        e,
        Method::POST,
        CARPETAS,
        token,
        Some(json!({"nombre": format!("{PREFIJO}{nombre}"), "departamento": departamento})),
        StatusCode::CREATED,
    )
    .await;
    id(&r).into()
}

fn ruta_subida(carpeta: &str, nombre: &str) -> String {
    format!("{DOCUMENTOS}?carpeta_id={carpeta}&nombre={PREFIJO}{nombre}")
}

async fn subir(e: &Entorno, token: &str, ruta: &str, tipo: &str, cuerpo: Body) -> Respuesta {
    qa_comun::enviar(
        &e.app,
        binario(Method::POST, ruta, Some(token), tipo, cuerpo),
    )
    .await
}

async fn documento(e: &Entorno, token: &str, carpeta: &str, nombre: &str) -> String {
    let r = subir(
        e,
        token,
        &ruta_subida(carpeta, nombre),
        "application/pdf",
        Body::from(PDF),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    id(&r.cuerpo).into()
}

async fn conceder(e: &Entorno, raiz: &str, carpeta: &str, usuario: &str, nivel: &str) {
    exito(
        e,
        Method::PUT,
        &format!("{CARPETAS}/{carpeta}/privilegios"),
        raiz,
        Some(json!({"usuario_id": usuario, "nivel": nivel})),
        StatusCode::OK,
    )
    .await;
}

async fn baja(e: &Entorno, token: &str, doc: &str) {
    exito(e, Method::DELETE, doc, token, None, StatusCode::NO_CONTENT).await;
}

#[tokio::test]
async fn rf02_sube_y_descarga_los_mismos_bytes() {
    // T-DOCS-D01
    probar(async |e| {
        let raiz = e.raiz().await;
        let c = carpeta(e, &raiz, "subidas", "VENT").await;
        let original: &[u8] = b"%PDF-1.4\n\x00\xff\x80";
        let r = subir(
            e,
            &raiz,
            &ruta_subida(&c, "binario.pdf"),
            "application/pdf",
            Body::from(original),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let ruta = format!("{DOCUMENTOS}/{}/contenido", id(&r.cuerpo));
        let (estado, descarga) = bytes(e, &ruta, &raiz).await;
        assert_eq!(estado, StatusCode::OK);
        assert_eq!(descarga.as_ref(), original);
    })
    .await;
}

#[tokio::test]
async fn rf02_envia_a_papelera_restaura_y_elimina_definitivamente() {
    // T-DOCS-D02
    probar(async |e| {
        let raiz = e.raiz().await;
        let c = carpeta(e, &raiz, "papelera", "VENT").await;
        let id = documento(e, &raiz, &c, "baja.pdf").await;
        let doc = format!("{DOCUMENTOS}/{id}");
        baja(e, &raiz, &doc).await;
        let papelera = exito(e, Method::GET, PAPELERA, &raiz, None, StatusCode::OK).await;
        assert!(
            elementos(&papelera["documentos"])
                .iter()
                .any(|d| d["id"] == id)
        );
        let activos = exito(
            e,
            Method::GET,
            &format!("{DOCUMENTOS}?carpeta_id={c}"),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        assert!(elementos(&activos["datos"]).is_empty());
        exito(
            e,
            Method::POST,
            &format!("{doc}/restaurar"),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let ficha = exito(e, Method::GET, &doc, &raiz, None, StatusCode::OK).await;
        assert_eq!(ficha["estado"], "activo");
        assert_eq!(
            bytes(e, &format!("{doc}/contenido"), &raiz)
                .await
                .1
                .as_ref(),
            PDF
        );
        let r = e
            .pedir(Method::POST, &format!("{doc}/eliminar"), Some(&raiz), None)
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        baja(e, &raiz, &doc).await;
        exito(
            e,
            Method::POST,
            &format!("{doc}/eliminar"),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let r = e.pedir(Method::GET, &doc, Some(&raiz), None).await;
        problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
    })
    .await;
}

#[tokio::test]
async fn rn18_vaciar_solo_elimina_lo_que_esta_en_papelera() {
    // T-DOCS-D03
    probar(async |e| {
        let raiz = e.raiz().await;
        let c = carpeta(e, &raiz, "vaciado", "VENT").await;
        let (jefe_id, jefe) = sesion(e, &raiz, "jefe-vaciado", "JEFE_DEPTO", Some("VENT")).await;
        conceder(e, &raiz, &c, &jefe_id, "gestionar").await;
        let activo = documento(e, &raiz, &c, "activo.pdf").await;
        let baja_id = documento(e, &raiz, &c, "eliminar.pdf").await;
        let en_papelera = format!("{DOCUMENTOS}/{baja_id}");
        baja(e, &raiz, &en_papelera).await;
        let ruta = format!("{PAPELERA}/vaciar");
        let v = exito(e, Method::POST, &ruta, &jefe, None, StatusCode::OK).await;
        assert_eq!(v["documentos"], 0);
        let v = exito(
            e,
            Method::POST,
            &format!("{ruta}?todo=true"),
            &jefe,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(v["documentos"], 1);
        assert_eq!(v["carpetas"], 0);
        let eliminado = e.pedir(Method::GET, &en_papelera, Some(&raiz), None).await;
        problema(&eliminado, StatusCode::NOT_FOUND, "no_encontrado", None);
        let (estado, contenido) =
            bytes(e, &format!("{DOCUMENTOS}/{activo}/contenido"), &raiz).await;
        assert_eq!(estado, StatusCode::OK);
        assert_eq!(contenido.as_ref(), PDF);
    })
    .await;
}

#[tokio::test]
async fn rf102_anade_y_quita_un_vinculo_a_un_cliente() {
    // T-DOCS-D04
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = e.cliente(&raiz, "Cliente ficticio de docs", 721).await;
        let c = carpeta(e, &raiz, "vinculos", "VENT").await;
        let doc = format!(
            "{DOCUMENTOS}/{}",
            documento(e, &raiz, &c, "vinculo.pdf").await
        );
        let ruta = format!("{doc}/vinculos");
        let vinculo = exito(
            e,
            Method::POST,
            &ruta,
            &raiz,
            Some(json!({"entidad": "terceros_cliente", "entidad_id": cliente})),
            StatusCode::CREATED,
        )
        .await;
        let ficha = exito(e, Method::GET, &doc, &raiz, None, StatusCode::OK).await;
        assert_eq!(ficha["vinculos"][0]["id"], id(&vinculo));
        assert_eq!(ficha["vinculos"][0]["entidad_id"], cliente);
        exito(
            e,
            Method::DELETE,
            &format!("{ruta}/{}", id(&vinculo)),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let ficha = exito(e, Method::GET, &doc, &raiz, None, StatusCode::OK).await;
        assert!(elementos(&ficha["vinculos"]).is_empty());
    })
    .await;
}

#[tokio::test]
async fn adr0004_un_vinculo_a_un_registro_inexistente_se_admite() {
    // T-DOCS-D04: el catálogo pedía 422, pero docs no comprueba registros ajenos (ADR-0004).
    probar(async |e| {
        let raiz = e.raiz().await;
        let c = carpeta(e, &raiz, "vinculo-ausente", "VENT").await;
        let doc = documento(e, &raiz, &c, "vinculo-ausente.pdf").await;
        let existe: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM terceros_cliente WHERE id = ?")
            .bind(u64::MAX)
            .fetch_one(&e.pool)
            .await
            .expect("cliente inexistente");
        assert_eq!(existe, 0);
        let r = e
            .pedir(
                Method::POST,
                &format!("{DOCUMENTOS}/{doc}/vinculos"),
                Some(&raiz),
                Some(json!({"entidad": "terceros_cliente", "entidad_id": u64::MAX.to_string()})),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    })
    .await;
}

#[tokio::test]
async fn rf102_un_nombre_repetido_en_la_misma_carpeta_da_409() {
    // T-DOCS-D05
    probar(async |e| {
        let raiz = e.raiz().await;
        let c = carpeta(e, &raiz, "duplicados", "VENT").await;
        let otra = carpeta(e, &raiz, "otra-carpeta", "VENT").await;
        let id = documento(e, &raiz, &c, "duplicado.pdf").await;
        let r = subir(
            e,
            &raiz,
            &ruta_subida(&c, "duplicado.pdf"),
            "application/pdf",
            Body::from(&b"duplicado rechazado"[..]),
        )
        .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        assert_ne!(documento(e, &raiz, &otra, "duplicado.pdf").await, id);
        let almacen = api::docs::almacen();
        assert_eq!(
            std::fs::read_dir(almacen.raiz().join("documentos"))
                .expect("objetos")
                .count(),
            2,
            "el alta rechazada no deja otro fichero"
        );
    })
    .await;
}

#[tokio::test]
async fn rf02_la_subida_valida_contenido_tamano_y_formato_mime() {
    // T-DOCS-D06 (el límite efectivo de T-DOCS-A02 se aplica en HTTP).
    probar(async |e| {
        let raiz = e.raiz().await;
        let c = carpeta(e, &raiz, "validacion", "VENT").await;
        let ruta = ruta_subida(&c, "validacion.pdf");
        let r = subir(e, &raiz, &ruta, "application/pdf", Body::empty()).await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("contenido"),
        );
        let r = subir(e, &raiz, &ruta, "pdf", Body::from(PDF)).await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("tipo_mime"),
        );

        // Axum limita el cuerpo a 100 MiB. Se admite 413 con campo, como en correo.
        const LIMITE: usize = 100 * 1024 * 1024;
        assert_eq!(api::docs::LIMITE_SUBIDA, LIMITE);
        let cuerpo = |exceso: bool| {
            let bloque = Bytes::from(vec![b'x'; 1024 * 1024]);
            let trozos = (0..100)
                .map(move |_| Ok::<_, std::io::Error>(bloque.clone()))
                .chain(exceso.then_some(Ok(Bytes::from_static(b"x"))));
            Body::from_stream(futures_util::stream::iter(trozos))
        };
        let r = subir(e, &raiz, &ruta, "application/pdf", cuerpo(true)).await;
        if r.status == StatusCode::PAYLOAD_TOO_LARGE {
            problema(
                &r,
                StatusCode::PAYLOAD_TOO_LARGE,
                "demasiado_grande",
                Some("contenido"),
            );
        } else {
            problema(
                &r,
                StatusCode::UNPROCESSABLE_ENTITY,
                "validacion",
                Some("contenido"),
            );
        }
        let r = subir(e, &raiz, &ruta, "application/pdf", cuerpo(false)).await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let ficha = exito(
            e,
            Method::GET,
            &format!("{DOCUMENTOS}/{}", id(&r.cuerpo)),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(ficha["tamano_bytes"], LIMITE as u64);
    })
    .await;
}

struct RutaProtegida {
    metodo: Method,
    ruta: String,
    json: Option<Value>,
    binaria: bool,
    denegada: StatusCode,
}

async fn comprobar_rutas(e: &Entorno) {
    use StatusCode as S;
    let raiz = e.raiz().await;
    let (usuario, token) = sesion(e, &raiz, "repartidor", "REPARTIDOR", Some("LOG")).await;
    let c = carpeta(e, &raiz, "rutas-protegidas", "VENT").await;
    let d = documento(e, &raiz, &c, "ruta.pdf").await;
    let cliente = e.cliente(&raiz, "Zona ficticia de docs", 722).await;
    let carpeta = format!("{CARPETAS}/{c}");
    let doc = format!("{DOCUMENTOS}/{d}");
    let zona = "/api/v1/docs/mi-zona";
    let archivo = format!("{zona}/archivos/{d}");
    let privilegio = json!({"usuario_id": usuario, "nivel": "leer"});
    let vinculo = exito(
        e,
        Method::POST,
        &format!("{doc}/vinculos"),
        &raiz,
        Some(json!({"entidad": "terceros_cliente", "entidad_id": cliente})),
        S::CREATED,
    )
    .await;
    let asignacion = exito(
        e,
        Method::PUT,
        &format!("{carpeta}/privilegios"),
        &raiz,
        Some(privilegio.clone()),
        S::OK,
    )
    .await;

    let ruta = |metodo, ruta: &str, json, denegada| RutaProtegida {
        metodo,
        ruta: ruta.into(),
        json,
        binaria: false,
        denegada,
    };
    let binaria = |metodo, ruta: String, denegada| RutaProtegida {
        metodo,
        ruta,
        json: None,
        binaria: true,
        denegada,
    };
    let rutas = [
        ruta(Method::GET, CARPETAS, None, S::FORBIDDEN),
        ruta(
            Method::POST,
            CARPETAS,
            Some(json!({"nombre": format!("{PREFIJO}sin-permiso"), "departamento": "VENT"})),
            S::FORBIDDEN,
        ),
        ruta(
            Method::POST,
            CARPETAS,
            Some(json!({
                "nombre": format!("{PREFIJO}sin-permiso-hija"),
                "carpeta_padre_id": c,
            })),
            S::UNPROCESSABLE_ENTITY,
        ),
        ruta(Method::GET, &carpeta, None, S::NOT_FOUND),
        ruta(
            Method::PATCH,
            &carpeta,
            Some(json!({"nombre": format!("{PREFIJO}renombrada")})),
            S::NOT_FOUND,
        ),
        ruta(Method::DELETE, &carpeta, None, S::NOT_FOUND),
        ruta(
            Method::POST,
            &format!("{carpeta}/restaurar"),
            None,
            S::NOT_FOUND,
        ),
        ruta(
            Method::POST,
            &format!("{carpeta}/eliminar"),
            None,
            S::NOT_FOUND,
        ),
        ruta(
            Method::GET,
            &format!("{carpeta}/privilegios"),
            None,
            S::NOT_FOUND,
        ),
        ruta(
            Method::PUT,
            &format!("{carpeta}/privilegios"),
            Some(privilegio),
            S::NOT_FOUND,
        ),
        ruta(
            Method::DELETE,
            &format!("{carpeta}/privilegios/{}", id(&asignacion)),
            None,
            S::NOT_FOUND,
        ),
        ruta(Method::GET, DOCUMENTOS, None, S::FORBIDDEN),
        binaria(
            Method::POST,
            ruta_subida(&c, "denegado.pdf"),
            S::UNPROCESSABLE_ENTITY,
        ),
        ruta(Method::GET, &doc, None, S::NOT_FOUND),
        ruta(
            Method::PATCH,
            &doc,
            Some(json!({"nombre": format!("{PREFIJO}renombrado.pdf")})),
            S::NOT_FOUND,
        ),
        ruta(Method::DELETE, &doc, None, S::NOT_FOUND),
        ruta(Method::GET, &format!("{doc}/contenido"), None, S::NOT_FOUND),
        binaria(Method::POST, format!("{doc}/versiones"), S::NOT_FOUND),
        ruta(
            Method::POST,
            &format!("{doc}/restaurar"),
            None,
            S::NOT_FOUND,
        ),
        ruta(Method::POST, &format!("{doc}/eliminar"), None, S::NOT_FOUND),
        ruta(
            Method::POST,
            &format!("{doc}/vinculos"),
            Some(json!({"entidad": "terceros_cliente", "entidad_id": cliente})),
            S::NOT_FOUND,
        ),
        ruta(
            Method::DELETE,
            &format!("{doc}/vinculos/{}", id(&vinculo)),
            None,
            S::NOT_FOUND,
        ),
        ruta(Method::GET, PAPELERA, None, S::FORBIDDEN),
        ruta(
            Method::POST,
            &format!("{PAPELERA}/vaciar"),
            None,
            S::FORBIDDEN,
        ),
        ruta(Method::GET, zona, None, S::FORBIDDEN),
        binaria(
            Method::POST,
            format!("{zona}/archivos?nombre={PREFIJO}zona.pdf"),
            S::FORBIDDEN,
        ),
        ruta(
            Method::PATCH,
            &archivo,
            Some(json!({"nombre": format!("{PREFIJO}zona.pdf")})),
            S::FORBIDDEN,
        ),
        ruta(Method::DELETE, &archivo, None, S::FORBIDDEN),
        ruta(
            Method::GET,
            &format!("{archivo}/contenido"),
            None,
            S::FORBIDDEN,
        ),
        binaria(Method::PUT, format!("{archivo}/contenido"), S::FORBIDDEN),
        ruta(
            Method::POST,
            &format!("/api/v1/docs/clientes/{cliente}/zona"),
            None,
            S::FORBIDDEN,
        ),
    ];

    let mut discrepancias = Vec::new();
    for r in rutas {
        for credencial in [None, Some(token.as_str())] {
            let respuesta = if r.binaria {
                qa_comun::enviar(
                    &e.app,
                    binario(
                        r.metodo.clone(),
                        &r.ruta,
                        credencial,
                        "application/pdf",
                        Body::from(PDF),
                    ),
                )
                .await
            } else {
                e.pedir(r.metodo.clone(), &r.ruta, credencial, r.json.clone())
                    .await
            };
            let esperado = if credencial.is_none() {
                S::UNAUTHORIZED
            } else {
                r.denegada
            };
            if respuesta.status != esperado {
                discrepancias.push(format!(
                    "{} {}: esperaba {esperado}, obtuvo {} ({})",
                    r.metodo, r.ruta, respuesta.status, respuesta.cuerpo
                ));
                continue;
            }
            let (codigo, campo) = match esperado {
                S::UNAUTHORIZED => ("no_autenticado", None),
                S::FORBIDDEN => ("prohibido", None),
                S::NOT_FOUND => ("no_encontrado", None),
                S::UNPROCESSABLE_ENTITY if r.binaria => ("validacion", Some("carpeta_id")),
                S::UNPROCESSABLE_ENTITY => ("validacion", Some("carpeta_padre_id")),
                _ => unreachable!("estado de un rechazo"),
            };
            problema(&respuesta, esperado, codigo, campo);
        }
    }
    assert!(discrepancias.is_empty(), "{}", discrepancias.join("\n"));
}

#[tokio::test]
async fn rf16_todas_las_rutas_exigen_sesion_y_rechazan_el_rol_sin_acceso() {
    // T-DOCS-E01, T-DOCS-E02, T-DOCS-E03, T-DOCS-E04
    probar(async |e| comprobar_rutas(e).await).await;
}

#[tokio::test]
async fn rf16_un_empleado_de_otro_departamento_no_ve_la_carpeta() {
    // T-DOCS-E01
    probar(async |e| {
        let raiz = e.raiz().await;
        let c = carpeta(e, &raiz, "solo-ventas", "VENT").await;
        let (ventas_id, ventas) = sesion(e, &raiz, "ventas", "VENTAS", Some("VENT")).await;
        let (_, compras) = sesion(e, &raiz, "compras", "COMPRAS", Some("COMP")).await;
        conceder(e, &raiz, &c, &ventas_id, "leer").await;
        let ruta = format!("{CARPETAS}/{c}");
        let visible = exito(e, Method::GET, &ruta, &ventas, None, StatusCode::OK).await;
        assert_eq!(visible["id"], c);
        let listado = exito(e, Method::GET, CARPETAS, &compras, None, StatusCode::OK).await;
        assert!(!elementos(&listado).iter().any(|d| d["id"] == c));
        let r = e.pedir(Method::GET, &ruta, Some(&compras), None).await;
        problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
    })
    .await;
}

async fn comprobar_edicion_del_jefe(e: &Entorno) {
    let raiz = e.raiz().await;
    let propia = carpeta(e, &raiz, "propia", "VENT").await;
    let ajena = carpeta(e, &raiz, "ajena", "COMP").await;
    let (jefe_id, jefe) = sesion(e, &raiz, "jefe-ventas", "JEFE_DEPTO", Some("VENT")).await;
    conceder(e, &raiz, &propia, &jefe_id, "gestionar").await;
    // RF-149: desde el 17 dic el jefe también necesita un privilegio en la rama ajena.
    conceder(e, &raiz, &ajena, &jefe_id, "leer").await;
    let propia = documento(e, &raiz, &propia, "propio.pdf").await;
    let ajeno = documento(e, &raiz, &ajena, "ajeno.pdf").await;
    let nombre = json!({"nombre": format!("{PREFIJO}editado.pdf")});
    exito(
        e,
        Method::PATCH,
        &format!("{DOCUMENTOS}/{propia}"),
        &jefe,
        Some(nombre.clone()),
        StatusCode::NO_CONTENT,
    )
    .await;
    exito(
        e,
        Method::GET,
        &format!("{CARPETAS}/{ajena}"),
        &jefe,
        None,
        StatusCode::OK,
    )
    .await;
    let ruta = format!("{DOCUMENTOS}/{ajeno}");
    exito(e, Method::GET, &ruta, &jefe, None, StatusCode::OK).await;
    let r = e
        .pedir(Method::PATCH, &ruta, Some(&jefe), Some(nombre))
        .await;
    problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
}

#[tokio::test]
async fn rf108_el_jefe_lee_la_rama_ajena_concedida_y_modifica_la_suya() {
    // T-DOCS-E02
    probar(async |e| comprobar_edicion_del_jefe(e).await).await;
}

#[tokio::test]
async fn rf108_la_concesion_del_superadmin_permite_editar_la_rama_ajena() {
    // T-DOCS-E03
    probar(async |e| {
        let raiz = e.raiz().await;
        let c = carpeta(e, &raiz, "compras-concedida", "COMP").await;
        let otra = carpeta(e, &raiz, "logistica-solo-lectura", "LOG").await;
        let doc = format!(
            "{DOCUMENTOS}/{}",
            documento(e, &raiz, &c, "compras.pdf").await
        );
        let otro = format!(
            "{DOCUMENTOS}/{}",
            documento(e, &raiz, &otra, "logistica.pdf").await
        );
        let (jefe_id, jefe) = sesion(e, &raiz, "jefe-concesion", "JEFE_DEPTO", Some("VENT")).await;
        conceder(e, &raiz, &c, &jefe_id, "leer").await;
        conceder(e, &raiz, &otra, &jefe_id, "leer").await;
        let nombre = format!("{PREFIJO}renombrado.pdf");
        let cambio = json!({"nombre": nombre});
        let r = e
            .pedir(Method::PATCH, &doc, Some(&jefe), Some(cambio.clone()))
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);

        // Hoja del cliente, bloque 3: con «escribir» no se renombra un documento de otra
        // persona (aquí, del superadministrador); hace falta gestionar la carpeta.
        conceder(e, &raiz, &c, &jefe_id, "escribir").await;
        let r = e
            .pedir(Method::PATCH, &doc, Some(&jefe), Some(cambio.clone()))
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        conceder(e, &raiz, &c, &jefe_id, "gestionar").await;
        exito(
            e,
            Method::PATCH,
            &doc,
            &jefe,
            Some(cambio.clone()),
            StatusCode::NO_CONTENT,
        )
        .await;
        let ficha = exito(e, Method::GET, &doc, &raiz, None, StatusCode::OK).await;
        assert_eq!(ficha["nombre"], nombre);
        let r = e
            .pedir(Method::PATCH, &otro, Some(&jefe), Some(cambio))
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
    })
    .await;
}

#[tokio::test]
async fn p08_solo_administracion_y_el_jefe_propio_pueden_borrar_definitivamente() {
    // T-DOCS-E04
    probar(async |e| {
        let raiz = e.raiz().await;
        let c = carpeta(e, &raiz, "borrado", "VENT").await;
        let (_, admin) = sesion(e, &raiz, "admin", "ADMIN", Some("ADM")).await;
        let (propio_id, propio) = sesion(e, &raiz, "jefe-propio", "JEFE_DEPTO", Some("VENT")).await;
        let (ajeno_id, ajeno) = sesion(e, &raiz, "jefe-ajeno", "JEFE_DEPTO", Some("COMP")).await;
        let (ventas_id, ventas) = sesion(e, &raiz, "empleado", "VENTAS", Some("VENT")).await;
        for usuario in [&propio_id, &ajeno_id, &ventas_id] {
            conceder(e, &raiz, &c, usuario, "gestionar").await;
        }
        for (nombre, autorizado) in [("root", &raiz), ("admin", &admin), ("jefe", &propio)] {
            let id = documento(e, &raiz, &c, &format!("borrar-{nombre}.pdf")).await;
            let doc = format!("{DOCUMENTOS}/{id}");
            baja(e, &ventas, &doc).await;
            let ruta = format!("{doc}/eliminar");
            for token in [&ventas, &ajeno] {
                let r = e.pedir(Method::POST, &ruta, Some(token), None).await;
                problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
            }
            exito(
                e,
                Method::POST,
                &ruta,
                autorizado,
                None,
                StatusCode::NO_CONTENT,
            )
            .await;
            let r = e.pedir(Method::GET, &doc, Some(&raiz), None).await;
            problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
        }
    })
    .await;
}

async fn empleado(e: &Entorno, token: &str) -> String {
    let ficha = exito(
        e,
        Method::POST,
        EMPLEADOS,
        token,
        Some(json!({
            "nombre": "Persona", "apellidos": "Ficticia",
            "documento_identidad": qa_comun::dni(70_000_723),
            "email_corporativo": e.interno("ficha"),
            "telefono": "910073723",
            "direccion": {
                "linea1": format!("{PREFIJO}Calle Ficticia"),
                "codigo_postal": "28001", "localidad": "Madrid", "provincia": "Madrid",
            },
            "departamento": "VENT", "puesto": "Puesto de prueba", "es_repartidor": false,
        })),
        StatusCode::CREATED,
    )
    .await;
    id(&ficha).into()
}

#[tokio::test]
async fn rf137_flota_archiva_y_lee_la_factura_asociada_al_mantenimiento() {
    // T-DOCS-C03
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, logistica) = sesion(e, &raiz, "logistica-factura", "LOGISTICA", Some("LOG")).await;
        let taller = exito(
            e,
            Method::POST,
            &format!("{FLOTA}/talleres"),
            &logistica,
            Some(json!({"nombre": format!("{PREFIJO}taller"), "telefono": "910073724"})),
            StatusCode::CREATED,
        )
        .await;
        let vehiculo = exito(
            e,
            Method::POST,
            &format!("{FLOTA}/vehiculos"),
            &logistica,
            Some(json!({"matricula": MATRICULA_FICTICIA})),
            StatusCode::CREATED,
        )
        .await;
        let mantenimiento = exito(
            e,
            Method::POST,
            &format!("{FLOTA}/mantenimientos"),
            &logistica,
            Some(json!({
                "vehiculo_id": id(&vehiculo),
                "taller_id": id(&taller),
                "tipo": "averia",
                "entrada": chrono::Utc::now().date_naive().to_string(),
            })),
            StatusCode::CREATED,
        )
        .await;
        let ruta = format!("{FLOTA}/mantenimientos/{}/factura", id(&mantenimiento));
        let nombre = format!("{PREFIJO}factura.pdf");
        let r = subir(
            e,
            &logistica,
            &format!("{ruta}?nombre={nombre}"),
            "application/pdf",
            Body::from(PDF),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let archivado: Option<u64> =
            sqlx::query_scalar("SELECT documento_id FROM flota_mantenimiento WHERE id = ?")
                .bind(numero(id(&mantenimiento)))
                .fetch_one(&e.pool)
                .await
                .expect("documento del mantenimiento");
        assert_eq!(archivado, Some(numero(id(&r.cuerpo))));
        let ficha = docs::interfaz::ficha_documento(
            &mut e.pool.acquire().await.expect("conexión"),
            archivado.expect("factura"),
        )
        .await
        .expect("ficha documental")
        .expect("documento archivado");
        assert_eq!(ficha.nombre, nombre);
        assert_eq!(ficha.version_actual, 1);
        let (estado, contenido) = bytes(e, &ruta, &logistica).await;
        assert_eq!(estado, StatusCode::OK);
        assert_eq!(contenido.as_ref(), PDF);
    })
    .await;
}

#[tokio::test]
async fn p05_el_jefe_sin_permiso_sensible_no_ve_los_documentos_de_rrhh() {
    // T-DOCS-E05 (protección de los archivos de T-DOCS-C02).
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, admin) = sesion(e, &raiz, "admin-rrhh", "ADMIN", Some("ADM")).await;
        let (jefe_id, jefe) = sesion(e, &raiz, "jefe-rrhh", "JEFE_DEPTO", Some("COMP")).await;
        let empleado = empleado(e, &admin).await;
        let ruta = format!("{EMPLEADOS}/{empleado}/documentos");
        for (tipo, periodo) in [("contrato", ""), ("nomina", "&periodo=2026-11")] {
            let subida = format!("{ruta}?tipo={tipo}&nombre={PREFIJO}{tipo}.pdf{periodo}");
            let r = subir(e, &jefe, &subida, "application/pdf", Body::from(PDF)).await;
            problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
            let r = subir(e, &admin, &subida, "application/pdf", Body::from(PDF)).await;
            assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
            let documento = id(&r.cuerpo);
            let descarga = format!("{ruta}/{documento}/contenido");
            let (estado, contenido) = bytes(e, &descarga, &admin).await;
            assert_eq!(estado, StatusCode::OK);
            assert_eq!(contenido.as_ref(), PDF);
            let r = e.pedir(Method::GET, &descarga, Some(&jefe), None).await;
            problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
            let r = e
                .pedir(
                    Method::GET,
                    &format!("{DOCUMENTOS}/{documento}"),
                    Some(&jefe),
                    None,
                )
                .await;
            problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
        }
        let r = e.pedir(Method::GET, &ruta, Some(&jefe), None).await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);

        let c = carpeta(e, &raiz, "archivo-de-ventas", "VENT").await;
        conceder(e, &raiz, &c, &jefe_id, "leer").await;
        let normal = documento(e, &raiz, &c, "publico.pdf").await;
        let r = subir(
            e,
            &admin,
            &format!("{}&sensible=true", ruta_subida(&c, "sensible.pdf")),
            "application/pdf",
            Body::from(PDF),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let sensible = id(&r.cuerpo);
        let listado = exito(
            e,
            Method::GET,
            &format!("{DOCUMENTOS}?carpeta_id={c}"),
            &jefe,
            None,
            StatusCode::OK,
        )
        .await;
        let docs = elementos(&listado["datos"]);
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0]["id"], normal);
        let r = e
            .pedir(
                Method::GET,
                &format!("{DOCUMENTOS}/{sensible}/contenido"),
                Some(&jefe),
                None,
            )
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
    })
    .await;
}

#[tokio::test]
async fn rf106_audita_consulta_descarga_edicion_movimiento_y_eliminacion() {
    // T-DOCS-F01
    probar(async |e| {
        let raiz = e.raiz().await;
        let origen = carpeta(e, &raiz, "origen-auditoria", "VENT").await;
        let destino = carpeta(e, &raiz, "destino-auditoria", "COMP").await;
        let d = documento(e, &raiz, &origen, "original.pdf").await;
        let ruta = format!("{DOCUMENTOS}/{d}");
        exito(e, Method::GET, &ruta, &raiz, None, StatusCode::OK).await;
        let (estado, _) = bytes(e, &format!("{ruta}/contenido"), &raiz).await;
        assert_eq!(estado, StatusCode::OK);
        let nuevo = format!("{PREFIJO}editado.pdf");
        exito(
            e,
            Method::PATCH,
            &ruta,
            &raiz,
            Some(json!({"nombre": nuevo})),
            StatusCode::NO_CONTENT,
        )
        .await;
        exito(
            e,
            Method::PATCH,
            &ruta,
            &raiz,
            Some(json!({"carpeta_id": destino})),
            StatusCode::NO_CONTENT,
        )
        .await;
        baja(e, &raiz, &ruta).await;
        exito(
            e,
            Method::POST,
            &format!("{ruta}/eliminar"),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let apuntes: Vec<(String, String, Option<String>, String)> = sqlx::query_as(
            "SELECT CAST(a.accion AS CHAR), p.codigo, a.valores_despues, CAST(a.resultado AS CHAR) \
             FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
             JOIN ident_departamento p ON p.id = a.departamento_id \
             WHERE a.modulo = 'docs' AND a.entidad = 'docs_documento' \
             AND a.entidad_id = ? AND u.login = ? ORDER BY a.id",
        )
        .bind(&d)
        .bind(e.interno("root"))
        .fetch_all(&e.pool)
        .await
        .expect("auditoría");
        let secuencia = apuntes
            .iter()
            .map(|(a, dep, _, r)| (a.as_str(), dep.as_str(), r.as_str()));
        assert_eq!(
            secuencia.collect::<Vec<_>>(),
            [
                ("alta", "VENT", "ok"),
                ("consulta", "VENT", "ok"),
                ("descarga", "VENT", "ok"),
                ("modificacion", "VENT", "ok"),
                ("modificacion", "COMP", "ok"),
                ("baja", "COMP", "ok"),
                ("eliminacion", "COMP", "ok"),
            ]
        );
        let detalle = |indice: usize| {
            serde_json::from_str::<Value>(apuntes[indice].2.as_deref().expect("valores del apunte"))
                .expect("JSON")
        };
        assert_eq!(detalle(2)["version"], 1);
        assert_eq!(detalle(3)["nombre"], nuevo);
        assert_eq!(detalle(4)["carpeta_id"], numero(&destino));
    })
    .await;
}

#[tokio::test]
async fn rnf08_si_falla_la_escritura_en_disco_no_queda_la_ficha() {
    // T-DOCS-F02
    probar(async |e| {
        let raiz = e.raiz().await;
        let c = carpeta(e, &raiz, "disco", "VENT").await;
        let almacen = api::docs::almacen();
        // La raíz es un fichero regular, así que no puede contener subdirectorios.
        std::fs::write(almacen.raiz(), b"raiz imposible").expect("bloquea el directorio");
        let ruta = ruta_subida(&c, "fallido.pdf");
        let r = subir(e, &raiz, &ruta, "application/pdf", Body::from(PDF)).await;
        problema(&r, StatusCode::SERVICE_UNAVAILABLE, "no_disponible", None);
        let filas: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM docs_documento WHERE carpeta_id = ?")
                .bind(numero(&c))
                .fetch_one(&e.pool)
                .await
                .expect("busca el documento tras el rollback");
        assert_eq!(filas, 0);
        std::fs::remove_file(almacen.raiz()).expect("restablece el almacén");
        let reintento = subir(e, &raiz, &ruta, "application/pdf", Body::from(PDF)).await;
        assert_eq!(
            reintento.status,
            StatusCode::CREATED,
            "{}",
            reintento.cuerpo
        );
    })
    .await;
}

#[tokio::test]
async fn rnf08_si_falla_la_version_en_bd_no_queda_el_fichero() {
    // T-DOCS-F02
    probar(async |e| {
        let raiz = e.raiz().await;
        let c = carpeta(e, &raiz, "fallo-insert-version", "VENT").await;
        // La versión se inserta después de escribir el fichero. Para que falle justo ahí, un
        // disparador de la prueba rechaza la versión de este documento. (Antes se usaba un autor
        // inexistente; desde el bloque 3 de la hoja la ficha ya lleva propietario con FK y
        // fallaría antes de llegar al disco.)
        sqlx::query(
            "CREATE TRIGGER prueba_docs_api_version_fallida BEFORE INSERT ON docs_version \
             FOR EACH ROW BEGIN \
               IF (SELECT nombre FROM docs_documento WHERE id = NEW.documento_id) \
                  = 'prueba-docs-api-version-fallida.pdf' THEN \
                 SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'fallo inyectado por la prueba'; \
               END IF; \
             END",
        )
        .execute(&e.pool)
        .await
        .expect("disparador de la prueba");
        let autor: u64 = sqlx::query_scalar("SELECT id FROM ident_usuario WHERE login = ?")
            .bind(e.interno("root"))
            .fetch_one(&e.pool)
            .await
            .expect("superadministrador de la prueba");
        let autor = ident::permisos::Sujeto {
            usuario_id: autor,
            activo: true,
            roles: vec![ident::permisos::RolAsignado::new("ADMIN", Some("ADM"))],
        };
        let almacen = api::docs::almacen();
        let docs = docs::servicio::ServicioDocs::new(e.pool.clone(), almacen.clone());
        let resultado = docs
            .subir_documento(
                &autor,
                &docs::documentos::NuevoDocumento {
                    nombre: concat!("prueba-docs-api-", "version-fallida.pdf"),
                    carpeta_id: numero(&c),
                    tipo_mime: Some("application/pdf"),
                    sensible: false,
                    propiedades: None,
                    comentario: None,
                },
                PDF.to_vec(),
            )
            .await;
        sqlx::query(DESPUES_FALLO_VERSION)
            .execute(&e.pool)
            .await
            .expect("quita el disparador");
        resultado.expect_err("falla la inserción de la versión");
        let objetos = std::fs::read_dir(almacen.raiz().join("documentos"))
            .expect("se alcanzó la escritura en disco");
        for objeto in objetos {
            let ruta = objeto.expect("directorio del documento").path();
            assert!(
                std::fs::read_dir(ruta)
                    .expect("directorio sin ficheros")
                    .next()
                    .is_none()
            );
        }
        let listado = exito(
            e,
            Method::GET,
            &format!("{DOCUMENTOS}?carpeta_id={c}"),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(listado["total"], 0);
    })
    .await;
}

#[tokio::test]
async fn rnf08_dos_subidas_simultaneas_guardan_ambas_versiones() {
    // T-DOCS-F03
    probar(async |e| {
        let raiz = e.raiz().await;
        let c = carpeta(e, &raiz, "simultaneas", "VENT").await;
        let d = documento(e, &raiz, &c, "simultaneo.pdf").await;
        let doc = format!("{DOCUMENTOS}/{d}");
        let ruta = format!("{doc}/versiones");
        let a = &b"version A"[..];
        let b = &b"version B"[..];
        let (ra, rb) = tokio::join!(
            subir(e, &raiz, &ruta, "application/pdf", Body::from(a)),
            subir(e, &raiz, &ruta, "application/pdf", Body::from(b)),
        );
        let mut numeros = Vec::new();
        for (r, esperado) in [(ra, a), (rb, b)] {
            assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
            let n = r.cuerpo["numero"].as_u64().expect("versión creada");
            numeros.push(n);
            let (estado, contenido) =
                bytes(e, &format!("{doc}/contenido?version={n}"), &raiz).await;
            assert_eq!(estado, StatusCode::OK);
            assert_eq!(contenido.as_ref(), esperado);
        }
        numeros.sort_unstable();
        assert_eq!(numeros, [2, 3]);
        let ficha = exito(e, Method::GET, &doc, &raiz, None, StatusCode::OK).await;
        assert_eq!(ficha["version_actual"], 3);
        let versiones: Vec<_> = elementos(&ficha["versiones"])
            .iter()
            .map(|v| v["numero"].as_u64().expect("versión numérica"))
            .collect();
        assert_eq!(versiones, [3, 2, 1]);
        let (estado, original) = bytes(e, &format!("{doc}/contenido?version=1"), &raiz).await;
        assert_eq!(estado, StatusCode::OK);
        assert_eq!(original.as_ref(), PDF);
    })
    .await;
}

#[tokio::test]
async fn hoja_solo_el_propietario_renombra_mueve_y_borra_lo_suyo() {
    // T-DOCS-H01 (hoja del cliente, bloque 3; RF-149, RF-141)
    probar(async |e| {
        let raiz = e.raiz().await;
        let c = carpeta(e, &raiz, "propietarios", "VENT").await;
        let (a_id, a) = sesion(e, &raiz, "propietaria", "VENTAS", Some("VENT")).await;
        let (b_id, b) = sesion(e, &raiz, "escritor", "COMPRAS", Some("COMP")).await;
        let (_, admin) = sesion(e, &raiz, "admin-prop", "ADMIN", Some("ADM")).await;
        conceder(e, &raiz, &c, &a_id, "escribir").await;
        conceder(e, &raiz, &c, &b_id, "escribir").await;

        // El documento es de quien lo sube; la ficha lo dice y sabe si se puede tocar.
        let doc_a = documento(e, &a, &c, "de-a.pdf").await;
        let ruta_a = format!("{DOCUMENTOS}/{doc_a}");
        let ficha = exito(e, Method::GET, &ruta_a, &a, None, StatusCode::OK).await;
        assert_eq!(ficha["propietario_id"], a_id.as_str(), "{ficha}");
        assert!(
            ficha["propietario_nombre"]
                .as_str()
                .is_some_and(|n| !n.is_empty())
        );
        assert_eq!(ficha["puede_tocar"], true);
        let listado = exito(
            e,
            Method::GET,
            &format!("{DOCUMENTOS}?carpeta_id={c}"),
            &b,
            None,
            StatusCode::OK,
        )
        .await;
        let fila = elementos(&listado["datos"])
            .iter()
            .find(|d| d["id"] == doc_a.as_str())
            .expect("el escritor ve el documento");
        assert_eq!(fila["puede_tocar"], false, "{fila}");

        // Con «escribir» se crea una subcarpeta y se sube lo propio...
        let sub = exito(
            e,
            Method::POST,
            CARPETAS,
            &b,
            Some(json!({"nombre": format!("{PREFIJO}sub-de-b"), "carpeta_padre_id": c})),
            StatusCode::CREATED,
        )
        .await;
        let sub = id(&sub).to_string();
        let doc_b = documento(e, &b, &c, "de-b.pdf").await;
        exito(
            e,
            Method::PATCH,
            &format!("{DOCUMENTOS}/{doc_b}"),
            &b,
            Some(json!({"nombre": format!("{PREFIJO}de-b-renombrado.pdf")})),
            StatusCode::NO_CONTENT,
        )
        .await;
        // ...pero no se renombra, mueve, borra ni se cambia el dueño de lo ajeno.
        for cambio in [
            json!({"nombre": format!("{PREFIJO}robado.pdf")}),
            json!({"carpeta_id": sub}),
            json!({"propietario_id": b_id}),
        ] {
            let r = e
                .pedir(Method::PATCH, &ruta_a, Some(&b), Some(cambio))
                .await;
            problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        }
        let r = e.pedir(Method::DELETE, &ruta_a, Some(&b), None).await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        let ficha = exito(e, Method::GET, &ruta_a, &a, None, StatusCode::OK).await;
        assert_eq!(ficha["nombre"], format!("{PREFIJO}de-a.pdf"));
        let denegados: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM nucleo_auditoria WHERE usuario_id = ? \
             AND entidad = 'docs_documento' AND entidad_id = ? AND resultado = 'denegado'",
        )
        .bind(numero(&b_id))
        .bind(&doc_a)
        .fetch_one(&e.pool)
        .await
        .expect("auditoría");
        assert!(denegados >= 4, "denegaciones apuntadas: {denegados}");

        // La propietaria sí; la administración cambia el dueño (a una cuenta que exista).
        exito(
            e,
            Method::PATCH,
            &ruta_a,
            &a,
            Some(json!({"nombre": format!("{PREFIJO}de-a-v2.pdf")})),
            StatusCode::NO_CONTENT,
        )
        .await;
        let r = e
            .pedir(
                Method::PATCH,
                &ruta_a,
                Some(&admin),
                Some(json!({"propietario_id": "999999999"})),
            )
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("propietario_id"),
        );
        exito(
            e,
            Method::PATCH,
            &ruta_a,
            &admin,
            Some(json!({"propietario_id": b_id})),
            StatusCode::NO_CONTENT,
        )
        .await;
        let r = e
            .pedir(
                Method::PATCH,
                &ruta_a,
                Some(&a),
                Some(json!({"nombre": format!("{PREFIJO}ya-no-es-mio.pdf")})),
            )
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        baja(e, &b, &ruta_a).await;
    })
    .await;
}

#[tokio::test]
async fn hoja_el_panel_de_administracion_ve_los_privilegios_por_usuario_y_por_rol() {
    // T-DOCS-H02 (hoja del cliente, bloque 3; RF-149)
    probar(async |e| {
        let raiz = e.raiz().await;
        let c = carpeta(e, &raiz, "panel", "VENT").await;
        let (u_id, u) = sesion(e, &raiz, "persona", "VENTAS", Some("VENT")).await;
        let (_, admin) = sesion(e, &raiz, "admin-panel", "ADMIN", Some("ADM")).await;
        conceder(e, &raiz, &c, &u_id, "escribir").await;
        exito(
            e,
            Method::PUT,
            &format!("{CARPETAS}/{c}/privilegios"),
            &raiz,
            Some(json!({"rol": "COMPRAS", "departamento": "COMP", "nivel": "leer"})),
            StatusCode::OK,
        )
        .await;
        let ruta = "/api/v1/docs/privilegios";
        let de_usuario = exito(
            e,
            Method::GET,
            &format!("{ruta}?usuario_id={u_id}"),
            &admin,
            None,
            StatusCode::OK,
        )
        .await;
        let fila = elementos(&de_usuario["asignaciones"])
            .iter()
            .find(|p| p["carpeta_id"] == c.as_str())
            .expect("asignación del usuario");
        assert_eq!(fila["nivel"], "escribir");
        assert!(
            fila["carpeta_ruta"]
                .as_str()
                .is_some_and(|r| r.starts_with("VENT / ") && r.contains("panel")),
            "{fila}"
        );
        assert!(
            elementos(&de_usuario["carpetas"])
                .iter()
                .any(|x| x["id"] == c.as_str())
        );
        let de_rol = exito(
            e,
            Method::GET,
            &format!("{ruta}?rol=COMPRAS&departamento=COMP"),
            &admin,
            None,
            StatusCode::OK,
        )
        .await;
        assert!(
            elementos(&de_rol["asignaciones"])
                .iter()
                .any(|p| p["carpeta_id"] == c.as_str() && p["nivel"] == "leer")
        );
        for consulta in ["", "?usuario_id=1&rol=VENTAS"] {
            let r = e
                .pedir(
                    Method::GET,
                    &format!("{ruta}{consulta}"),
                    Some(&admin),
                    None,
                )
                .await;
            problema(&r, StatusCode::UNPROCESSABLE_ENTITY, "validacion", None);
        }
        let r = e
            .pedir(
                Method::GET,
                &format!("{ruta}?usuario_id={u_id}"),
                Some(&u),
                None,
            )
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
    })
    .await;
}
