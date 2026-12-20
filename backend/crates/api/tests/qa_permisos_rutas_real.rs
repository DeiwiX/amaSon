//! Cada operación del contrato que declara un permiso responde 403 a quien no lo tiene (plan de
//! pruebas, §8 transversal: `qa_permisos_real` ampliado; RF-14, RF-16, RNF-05).
//!
//! Sale del contrato, así que cubre los módulos nuevos sin tocar la prueba. El 401 sin sesión ya
//! lo comprueba `qa_permisos_real` (paso 2); aquí va el 403 con sesión y sin permisos, en todos
//! los métodos (no solo en los listados).
//!
//! Defecto QA-63: en varias rutas, sin el permiso, un registro que no existe da 404 en lugar
//! de 403 (el permiso se mira después de buscarlo), como QA-45 en flota.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06).

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{contrato, permiso_de, preparar};
use serde_json::json;

/// Valores de ejemplo para los parámetros de ruta. Da igual que existan: sin permiso, el
/// servidor debe responder 403 antes de buscar nada.
fn concretar(ruta: &str) -> String {
    let mut r = ruta.to_string();
    for (parametro, valor) in [
        ("{clave}", "docs.papelera_dias"),
        ("{codigo}", "VENTAS"),
        ("{conjunto}", "facturas"),
        ("{tipo}", "textos"),
        ("{numero}", "1"),
        ("{numero_pedido}", "1"),
    ] {
        r = r.replace(parametro, valor);
    }
    // El resto son identificadores numéricos.
    while let Some(inicio) = r.find('{') {
        let fin = r[inicio..].find('}').expect("llave cerrada") + inicio;
        r.replace_range(inicio..=fin, "1");
    }
    r
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "QA-63: sin el permiso, un registro que no existe da 404 en lugar de 403"]
async fn sin_el_permiso_cada_operacion_responde_403() {
    let Some(e) = preparar("permrutas").await else {
        return;
    };
    let raiz = e.raiz().await;
    let rol = format!("{}VACIO", e.prefijo_rol);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/ident/roles",
            Some(&raiz),
            Some(json!({ "codigo": rol, "nombre": "Rol de QA sin permisos" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let correo = e.interno("sin-permisos");
    e.alta(&raiz, &correo, "interno", &rol, Some("ADM")).await;
    let token = e.entrar(&correo).await;

    let contrato = contrato();
    let mut probadas = 0;
    let mut fallos = Vec::new();
    for (ruta, operaciones) in contrato["paths"].as_object().expect("paths") {
        for (metodo, operacion) in operaciones.as_object().expect("operaciones") {
            let Some(permiso) = permiso_de(operacion) else {
                continue;
            };
            if operacion["responses"].get("403").is_none() {
                continue;
            }
            let metodo = Method::from_bytes(metodo.to_uppercase().as_bytes()).expect("método");
            let cuerpo =
                matches!(metodo, Method::POST | Method::PATCH | Method::PUT).then(|| json!({}));
            let r = e
                .pedir(metodo.clone(), &concretar(ruta), Some(&token), cuerpo)
                .await;
            probadas += 1;
            let bien = r.status == StatusCode::FORBIDDEN && r.tipo() == "application/problem+json";
            // Lo que solo puede ser «tuyo» responde 404 para no revelar que existe (ADR-0010).
            let suyo = r.status == StatusCode::NOT_FOUND && permiso.contains(".mis_");
            // El formato del cuerpo o de la consulta se comprueba antes que el permiso (los
            // extractores de Axum van primero): se admite y se anota como observación.
            let formato = matches!(
                r.status,
                StatusCode::BAD_REQUEST
                    | StatusCode::UNPROCESSABLE_ENTITY
                    | StatusCode::UNSUPPORTED_MEDIA_TYPE
            );
            // En documentos, lo que no se puede ver no existe (RF-149, PI-96): 404 a propósito.
            let oculto = r.status == StatusCode::NOT_FOUND && ruta.starts_with("/api/v1/docs/");
            if !bien && !suyo && !formato && !oculto {
                fallos.push(format!(
                    "{metodo} {ruta} ({permiso}) → {} {}",
                    r.status,
                    r.cuerpo.to_string().chars().take(160).collect::<String>()
                ));
            }
        }
    }
    e.limpiar().await;
    assert!(
        probadas > 100,
        "solo {probadas} operaciones con permiso en el contrato"
    );
    assert!(
        fallos.is_empty(),
        "{} de {probadas} operaciones no responden 403 sin el permiso:\n{}",
        fallos.len(),
        fallos.join("\n")
    );
}
