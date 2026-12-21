//! Inyección en filtros y búsquedas (plan de pruebas, §8 transversal: `qa_seguridad_real`
//! ampliado; RNF-05, RNF-08).
//!
//! Para cada listado del contrato sin parámetros de ruta, prueba cada parámetro de texto de la
//! consulta con valores que rompen una consulta SQL mal montada o una ruta de fichero. Con el
//! superadministrador (que ve todo), ninguno puede dar 500 ni devolver un error de la base de
//! datos; tampoco puede cambiar nada (se comprueba que la tabla de usuarios sigue igual).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06).

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{contrato, preparar};

const VALORES: [&str; 6] = [
    "%27%20OR%20%271%27%3D%271",
    "%27%3B%20DROP%20TABLE%20ident_usuario%3B--",
    "%25%5F%5C",
    "..%2F..%2Fetc%2Fpasswd",
    "%22%29%20UNION%20SELECT%201--",
    "%00",
];

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn los_filtros_no_se_dejan_inyectar() {
    let Some(e) = preparar("inyeccion").await else {
        return;
    };
    let raiz = e.raiz().await;
    let usuarios = async || -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM ident_usuario")
            .fetch_one(&e.pool)
            .await
            .expect("recuento")
    };
    let antes = usuarios().await;

    let contrato = contrato();
    let mut probadas = 0;
    let mut fallos = Vec::new();
    for (ruta, operaciones) in contrato["paths"].as_object().expect("paths") {
        let Some(operacion) = operaciones.get("get") else {
            continue;
        };
        if ruta.contains('{') {
            continue;
        }
        let parametros: Vec<&str> = operacion["parameters"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["in"] == "query" && p["schema"]["type"] == "string")
            .filter(|p| p["schema"].get("format").is_none() && p["schema"].get("enum").is_none())
            .filter_map(|p| p["name"].as_str())
            .collect();
        for parametro in parametros {
            for valor in VALORES {
                let url = format!("{ruta}?{parametro}={valor}");
                let r = e.pedir(Method::GET, &url, Some(&raiz), None).await;
                probadas += 1;
                let texto = r.cuerpo.to_string().to_lowercase();
                if r.status == StatusCode::INTERNAL_SERVER_ERROR
                    || texto.contains("sql syntax")
                    || texto.contains("mariadb")
                    || texto.contains("root:")
                {
                    fallos.push(format!("GET {url} → {} {}", r.status, r.cuerpo));
                }
            }
        }
    }
    assert_eq!(usuarios().await, antes, "la tabla de usuarios ha cambiado");
    e.limpiar().await;
    assert!(probadas > 50, "solo {probadas} peticiones");
    assert!(
        fallos.is_empty(),
        "{} de {probadas} peticiones fallan:\n{}",
        fallos.len(),
        fallos.join("\n")
    );
}
