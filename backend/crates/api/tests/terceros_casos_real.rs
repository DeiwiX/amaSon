//! Casos del catálogo de terceros contra la BD de pruebas. PI-89 y la matriz conceden
//! `terceros.solicitudes_resolver` también a los jefes de departamento (T-TERC-E02).

mod qa_comun;

use std::panic::{AssertUnwindSafe, resume_unwind};

use axum::http::{Method, StatusCode};
use futures_util::FutureExt;
use qa_comun::{Entorno, Respuesta, dni};
use serde_json::{Value, json};
use terceros::servicio::ServicioTerceros;
use terceros::solicitudes::CorreoDeNoRegistrado;
use tokio::sync::Mutex;

const CLIENTES: &str = "/api/v1/terceros/clientes";
const PROVEEDORES: &str = "/api/v1/terceros/proveedores";
const SOLICITUDES: &str = "/api/v1/terceros/solicitudes";
const INEXISTENTE: u64 = u64::MAX;

// raiz() da de alta al primer superadministrador de la BD. Cada caso lo crea y lo borra.
static TURNO: Mutex<()> = Mutex::const_new(());

async fn probar(caso: impl AsyncFnOnce(&Entorno)) {
    let _turno = TURNO.lock().await;
    let Some(mut e) = qa_comun::preparar("terceros").await else {
        return;
    };
    e.prefijo = "prueba-terceros-".into();
    limpiar(&e).await;
    let resultado = AssertUnwindSafe(caso(&e)).catch_unwind().await;
    limpiar(&e).await;
    if let Err(error) = resultado {
        resume_unwind(error);
    }
}

async fn limpiar(e: &Entorno) {
    // Los apuntes no tienen FK al usuario. El alta de la solicitud aún no tiene actor.
    sqlx::query(
        "DELETE a FROM nucleo_auditoria a LEFT JOIN ident_usuario u ON u.id = a.usuario_id \
         LEFT JOIN ident_usuario alta ON a.entidad = 'ident_usuario' AND a.usuario_id IS NULL \
             AND a.entidad_id = CAST(alta.id AS CHAR) \
         LEFT JOIN terceros_solicitud s ON a.entidad = 'terceros_solicitud' \
             AND a.entidad_id = CAST(s.id AS CHAR) \
         WHERE u.login LIKE ? OR alta.login LIKE ? OR s.email LIKE ?",
    )
    .bind(format!("{}%@amason.example", e.prefijo))
    .bind(format!("{}%@amason.example", e.prefijo))
    .bind(format!("{}%@externo.example", e.prefijo))
    .execute(&e.pool)
    .await
    .expect("limpieza de auditoría");
    e.limpiar().await;
    sqlx::query("DELETE FROM terceros_direccion WHERE linea1 LIKE ?")
        .bind(format!("{}%", e.prefijo))
        .execute(&e.pool)
        .await
        .expect("limpieza de direcciones");
}

async fn sesion(e: &Entorno, raiz: &str, rol: &str, departamento: &str) -> (String, String) {
    let correo = e.interno(&rol.to_ascii_lowercase());
    let id = e
        .alta(raiz, &correo, "interno", rol, Some(departamento))
        .await;
    (id, e.entrar(&correo).await)
}

fn direccion(e: &Entorno) -> Value {
    json!({
        "linea1": format!("{}calle", e.prefijo),
        "codigo_postal": "28001",
        "localidad": "Madrid",
        "provincia": "Madrid",
    })
}

fn datos_ficha(e: &Entorno, ruta: &str, sufijo: &str, documento: &str) -> Value {
    let nombre = format!("{}{sufijo}", e.prefijo);
    let mut datos = json!({
        "documento_fiscal": documento,
        "email": e.externo(sufijo),
        "telefono": "910 123 456",
        "direccion": direccion(e),
    });
    if ruta == CLIENTES {
        datos["tipo"] = json!("particular");
        datos["nombre"] = json!(nombre);
        datos["apellidos"] = json!("De Prueba");
    } else {
        datos["razon_social"] = json!(nombre);
    }
    datos
}

fn estado(r: &Respuesta, esperado: StatusCode) {
    assert_eq!(r.status, esperado, "{}", r.cuerpo);
}

fn problema(r: &Respuesta, esperado: StatusCode, codigo: &str, campo: Option<&str>) {
    estado(r, esperado);
    assert_eq!(r.tipo(), "application/problem+json");
    assert_eq!(r.cuerpo["status"], esperado.as_u16());
    assert_eq!(r.cuerpo["codigo"], codigo);
    assert_eq!(
        r.cuerpo["type"],
        format!("https://amason.local/problemas/{codigo}")
    );
    for texto in ["title", "detail"] {
        assert!(
            r.cuerpo[texto].as_str().is_some_and(|s| !s.is_empty()),
            "{}",
            r.cuerpo
        );
    }
    if let Some(campo) = campo {
        assert_eq!(r.cuerpo["campo"], campo);
    }
}

async fn crear_ficha(e: &Entorno, token: &str, ruta: &str, datos: Value) -> String {
    let r = e.pedir(Method::POST, ruta, Some(token), Some(datos)).await;
    estado(&r, StatusCode::CREATED);
    let prefijo = if ruta == CLIENTES { "CLI-" } else { "PRV-" };
    assert!(
        r.cuerpo["codigo"]
            .as_str()
            .is_some_and(|c| c.starts_with(prefijo))
    );
    r.cuerpo["id"].as_str().expect("id de la ficha").to_owned()
}

async fn comprobar_crud(e: &Entorno, token: &str, ruta: &str) {
    let documento = dni(73_210_001);
    let datos = datos_ficha(e, ruta, "crud", &documento);
    let id = crear_ficha(e, token, ruta, datos.clone()).await;
    let ficha = format!("{ruta}/{id}");

    let invalido = datos_ficha(e, ruta, "invalido", "12345678A");
    let r = e
        .pedir(Method::POST, ruta, Some(token), Some(invalido))
        .await;
    problema(
        &r,
        StatusCode::UNPROCESSABLE_ENTITY,
        "validacion",
        Some("documento_fiscal"),
    );

    let r = e
        .pedir(
            Method::GET,
            &format!("{ruta}/{INEXISTENTE}"),
            Some(token),
            None,
        )
        .await;
    problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);

    let duplicado = datos_ficha(e, ruta, "otro-correo", &documento);
    let r = e
        .pedir(Method::POST, ruta, Some(token), Some(duplicado))
        .await;
    problema(&r, StatusCode::CONFLICT, "conflicto", None);

    let listado = format!("{ruta}?buscar={}crud", e.prefijo);
    let r = e.pedir(Method::GET, &listado, Some(token), None).await;
    estado(&r, StatusCode::OK);
    assert_eq!(r.cuerpo["total"], 1);
    assert_eq!(r.cuerpo["datos"][0]["id"], id);

    let r = e.pedir(Method::GET, &ficha, Some(token), None).await;
    estado(&r, StatusCode::OK);
    assert_eq!(r.cuerpo["documento_fiscal"], documento);
    assert_eq!(r.cuerpo["email"], datos["email"]);

    let cambio = json!({ "telefono": "910 654 321" });
    let r = e
        .pedir(Method::PATCH, &ficha, Some(token), Some(cambio))
        .await;
    estado(&r, StatusCode::NO_CONTENT);
    let r = e.pedir(Method::DELETE, &ficha, Some(token), None).await;
    estado(&r, StatusCode::NO_CONTENT);
    let r = e.pedir(Method::GET, &ficha, Some(token), None).await;
    estado(&r, StatusCode::OK);
    assert_eq!(r.cuerpo["telefono"], "910654321");
    assert_eq!(r.cuerpo["estado"], "baja");
}

// T-TERC-D01.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf03_crud_de_clientes_y_errores_de_alta_y_consulta() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, ventas) = sesion(e, &raiz, "VENTAS", "VENT").await;
        comprobar_crud(e, &ventas, CLIENTES).await;
    })
    .await;
}

// T-TERC-D02.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf112_crud_de_proveedores_y_errores_de_alta_y_consulta() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, compras) = sesion(e, &raiz, "COMPRAS", "COMP").await;
        comprobar_crud(e, &compras, PROVEEDORES).await;
    })
    .await;
}

async fn solicitud(e: &Entorno, sufijo: &str) -> String {
    let id = ServicioTerceros::new(e.pool.clone())
        .recibir_correo_de_no_registrado(&CorreoDeNoRegistrado {
            nombre: &format!("{}{sufijo}", e.prefijo),
            email: &e.externo(sufijo),
            telefono: Some("910123456"),
            destinatario_usuario_id: None,
            destinatario_email: &e.interno("root"),
            asunto: "Solicitud de colaboracion",
            texto: "Queremos colaborar con amaSón.",
        })
        .await
        .expect("solicitud pendiente");
    format!("{SOLICITUDES}/{id}")
}

fn aprobacion(e: &Entorno, numero: u32) -> Value {
    json!({
        "tipo": "cliente",
        "documento_fiscal": dni(numero),
        "direccion": direccion(e),
    })
}

// T-TERC-D03 y transiciones T-TERC-A03.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf98_lista_responde_y_resuelve_solicitudes_sin_reabrirlas() {
    probar(async |e| {
        let token = e.raiz().await;
        let token = Some(token.as_str());
        let aceptar = solicitud(e, "aceptar").await;
        let rechazar = solicitud(e, "rechazar").await;
        let lista = format!("{SOLICITUDES}?estado=pendiente&buscar={}", e.prefijo);
        let r = e.pedir(Method::GET, &lista, token, None).await;
        estado(&r, StatusCode::OK);
        assert_eq!(r.cuerpo["total"], 2);
        let filas = r.cuerpo["datos"].as_array().expect("solicitudes");
        for ruta in [&aceptar, &rechazar] {
            let id = ruta.rsplit('/').next().expect("id");
            assert!(
                filas
                    .iter()
                    .any(|f| f["id"] == id && f["estado"] == "pendiente")
            );
        }

        let r = e.pedir(Method::GET, &aceptar, token, None).await;
        estado(&r, StatusCode::OK);
        assert_eq!(r.cuerpo["texto"], "Queremos colaborar con amaSón.");
        let texto = "¿Podéis aportar más información?";
        let r = e
            .pedir(
                Method::POST,
                &format!("{aceptar}/responder"),
                token,
                Some(json!({ "texto": texto })),
            )
            .await;
        estado(&r, StatusCode::NO_CONTENT);
        let r = e.pedir(Method::GET, &aceptar, token, None).await;
        estado(&r, StatusCode::OK);
        assert_eq!(r.cuerpo["estado"], "pendiente");
        let mensajes = r.cuerpo["mensajes"].as_array().expect("conversación");
        assert!(mensajes.iter().any(|m| m["texto"] == texto));

        let ruta_aprobar = format!("{aceptar}/aprobar");
        let datos = aprobacion(e, 73_210_002);
        let r = e
            .pedir(Method::POST, &ruta_aprobar, token, Some(datos.clone()))
            .await;
        estado(&r, StatusCode::OK);
        assert_eq!(r.cuerpo["tipo"], "cliente");
        assert!(r.cuerpo["ficha_id"].is_string());
        let r = e
            .pedir(Method::POST, &ruta_aprobar, token, Some(datos))
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);

        let motivo = "Falta documentación";
        let datos = json!({ "motivo": motivo });
        let r = e
            .pedir(
                Method::POST,
                &format!("{rechazar}/rechazar"),
                token,
                Some(datos.clone()),
            )
            .await;
        estado(&r, StatusCode::NO_CONTENT);
        let r = e
            .pedir(
                Method::POST,
                &format!("{aceptar}/rechazar"),
                token,
                Some(datos),
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let r = e
            .pedir(
                Method::POST,
                &format!("{rechazar}/aprobar"),
                token,
                Some(aprobacion(e, 73_210_003)),
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);

        let r = e.pedir(Method::GET, &aceptar, token, None).await;
        estado(&r, StatusCode::OK);
        assert_eq!(r.cuerpo["estado"], "aprobada");
        let r = e.pedir(Method::GET, &rechazar, token, None).await;
        estado(&r, StatusCode::OK);
        assert_eq!(r.cuerpo["estado"], "rechazada");
        assert_eq!(r.cuerpo["motivo_resolucion"], motivo);
    })
    .await;
}

// T-TERC-E01.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rnf05_todas_las_rutas_exigen_sesion_y_permiso() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, ventas) = sesion(e, &raiz, "VENTAS", "VENT").await;
        let (_, compras) = sesion(e, &raiz, "COMPRAS", "COMP").await;
        let cliente = datos_ficha(e, CLIENTES, "cliente", &dni(73_210_004));
        let proveedor = datos_ficha(e, PROVEEDORES, "proveedor", &dni(73_210_005));
        let id_cliente = crear_ficha(e, &ventas, CLIENTES, cliente.clone()).await;
        let id_proveedor = crear_ficha(e, &compras, PROVEEDORES, proveedor.clone()).await;
        let pendiente = solicitud(e, "permisos").await;

        let ficha_cliente = format!("{CLIENTES}/{id_cliente}");
        let ficha_proveedor = format!("{PROVEEDORES}/{id_proveedor}");
        let mut rutas = Vec::new();
        for (coleccion, ficha, datos, sin_permiso) in [
            (CLIENTES, ficha_cliente, cliente, compras.as_str()),
            (PROVEEDORES, ficha_proveedor, proveedor, ventas.as_str()),
        ] {
            rutas.extend([
                (Method::GET, coleccion.to_owned(), None, sin_permiso),
                (Method::POST, coleccion.to_owned(), Some(datos), sin_permiso),
                (Method::GET, ficha.clone(), None, sin_permiso),
                (
                    Method::PATCH,
                    ficha.clone(),
                    Some(json!({ "telefono": "910123457" })),
                    sin_permiso,
                ),
                (Method::DELETE, ficha.clone(), None, sin_permiso),
                (
                    Method::POST,
                    format!("{ficha}/reactivar"),
                    None,
                    sin_permiso,
                ),
            ]);
        }
        rutas.extend([
            (Method::GET, SOLICITUDES.to_owned(), None, ventas.as_str()),
            (Method::GET, pendiente.clone(), None, ventas.as_str()),
            (
                Method::POST,
                format!("{pendiente}/responder"),
                Some(json!({ "texto": "Respuesta" })),
                ventas.as_str(),
            ),
            (
                Method::POST,
                format!("{pendiente}/aprobar"),
                Some(aprobacion(e, 73_210_006)),
                ventas.as_str(),
            ),
            (
                Method::POST,
                format!("{pendiente}/rechazar"),
                Some(json!({ "motivo": "Motivo" })),
                ventas.as_str(),
            ),
        ]);

        for (metodo, ruta, cuerpo, sin_permiso) in rutas {
            for (token, esperado) in [
                (None, StatusCode::UNAUTHORIZED),
                (Some(sin_permiso), StatusCode::FORBIDDEN),
            ] {
                let r = e.pedir(metodo.clone(), &ruta, token, cuerpo.clone()).await;
                assert_eq!(r.status, esperado, "{metodo} {ruta}: {}", r.cuerpo);
            }
        }
    })
    .await;
}

// T-TERC-E02.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rn13_solo_los_roles_con_permiso_pueden_aprobar_solicitudes() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, administrativo) = sesion(e, &raiz, "ADMINISTRATIVO", "ADM").await;
        let (_, admin) = sesion(e, &raiz, "ADMIN", "ADM").await;
        let (_, jefe) = sesion(e, &raiz, "JEFE_DEPTO", "VENT").await;

        for (sufijo, autorizado, numero) in [
            ("admin-aprueba", &admin, 73_210_007),
            ("jefe-aprueba", &jefe, 73_210_008),
        ] {
            let pendiente = solicitud(e, sufijo).await;
            let ruta = format!("{pendiente}/aprobar");
            let datos = aprobacion(e, numero);
            let r = e
                .pedir(
                    Method::POST,
                    &ruta,
                    Some(&administrativo),
                    Some(datos.clone()),
                )
                .await;
            problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
            let r = e
                .pedir(Method::GET, &pendiente, Some(autorizado), None)
                .await;
            estado(&r, StatusCode::OK);
            assert_eq!(r.cuerpo["estado"], "pendiente");
            let r = e
                .pedir(Method::POST, &ruta, Some(autorizado), Some(datos))
                .await;
            estado(&r, StatusCode::OK);
            let r = e
                .pedir(Method::GET, &pendiente, Some(autorizado), None)
                .await;
            estado(&r, StatusCode::OK);
            assert_eq!(r.cuerpo["estado"], "aprobada");
        }
    })
    .await;
}

// T-TERC-F01.
// [PROVISIONAL · PI-112] Auditoría de actividad de trabajadores.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf106_alta_cambio_y_baja_de_cliente_quedan_en_la_auditoria() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (actor, ventas) = sesion(e, &raiz, "VENTAS", "VENT").await;
        let datos = datos_ficha(e, CLIENTES, "auditoria", &dni(73_210_009));
        let email = datos["email"].clone();
        let id = crear_ficha(e, &ventas, CLIENTES, datos).await;
        let ficha = format!("{CLIENTES}/{id}");
        let nombre = format!("{}modificado", e.prefijo);
        let r = e
            .pedir(Method::PATCH, &ficha, Some(&ventas), Some(json!({ "nombre": nombre })))
            .await;
        estado(&r, StatusCode::NO_CONTENT);
        let r = e.pedir(Method::DELETE, &ficha, Some(&ventas), None).await;
        estado(&r, StatusCode::NO_CONTENT);

        let ruta = format!(
            "/api/v1/ident/auditoria?modulo=terceros&entidad=terceros_cliente&entidad_id={id}&resultado=ok"
        );
        let r = e.pedir(Method::GET, &ruta, Some(&raiz), None).await;
        estado(&r, StatusCode::OK);
        let apuntes = r.cuerpo["datos"].as_array().expect("apuntes de auditoría");
        assert_eq!(apuntes.len(), 3, "{apuntes:?}");
        for (accion, campo, valor) in [
            ("alta", "email", email),
            ("modificacion", "nombre", json!(nombre)),
            ("baja", "estado", json!("baja")),
        ] {
            let apunte = apuntes
                .iter()
                .find(|a| a["accion"] == accion)
                .expect(accion);
            assert_eq!(apunte["entidad_id"], id);
            assert_eq!(apunte["usuario"]["id"], actor);
            assert_eq!(apunte["valores_despues"][campo], valor);
        }
    })
    .await;
}

// T-TERC-F02.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rnf08_la_baja_conserva_el_cliente_y_permite_reactivarlo() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, ventas) = sesion(e, &raiz, "VENTAS", "VENT").await;
        let datos = datos_ficha(e, CLIENTES, "reactivar", &dni(73_210_010));
        let id = crear_ficha(e, &ventas, CLIENTES, datos.clone()).await;
        let ficha = format!("{CLIENTES}/{id}");
        let token = Some(ventas.as_str());

        let r = e
            .pedir(Method::DELETE, &format!("{ficha}?motivo=Cese"), token, None)
            .await;
        estado(&r, StatusCode::NO_CONTENT);
        let r = e.pedir(Method::GET, &ficha, token, None).await;
        estado(&r, StatusCode::OK);
        assert_eq!(r.cuerpo["id"], id);
        assert_eq!(r.cuerpo["email"], datos["email"]);
        assert_eq!(r.cuerpo["estado"], "baja");
        assert_eq!(r.cuerpo["motivo_baja"], "Cese");
        assert!(r.cuerpo["fecha_baja"].is_string());

        let r = e
            .pedir(Method::POST, &format!("{ficha}/reactivar"), token, None)
            .await;
        estado(&r, StatusCode::NO_CONTENT);
        let r = e.pedir(Method::GET, &ficha, token, None).await;
        estado(&r, StatusCode::OK);
        assert_eq!(r.cuerpo["id"], id);
        assert_eq!(r.cuerpo["email"], datos["email"]);
        assert_eq!(r.cuerpo["estado"], "alta");
        assert!(r.cuerpo.get("fecha_baja").is_none());
    })
    .await;
}
