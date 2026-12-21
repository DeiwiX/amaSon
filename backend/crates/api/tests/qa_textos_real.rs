//! Cada clave `pantalla.elemento` que usa el frontend existe en los contenidos del servidor
//! (plan de pruebas, §8 transversal: `qa_textos_real`; RF-139, RN-27, ADR-0012).
//!
//! Lee las claves de los ficheros `*.textos.ts` del frontend y comprueba que están en
//! `nucleo_contenido_texto` (lo que sirve `GET /api/v1/contenidos`) después de migrar.
//!
//! Defecto QA-64: el servidor ya sirve `/contenidos`, pero los textos del frontend siguen en el
//! código ([PROVISIONAL · RF-139]) y casi ninguna de sus claves está en la base de datos.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`.

mod qa_comun;

use std::collections::BTreeSet;
use std::path::Path;

use qa_comun::preparar;

/// Claves `'pantalla.elemento':` de los ficheros `*.textos.ts` bajo `dir`.
fn claves_del_frontend(dir: &Path, claves: &mut BTreeSet<String>) {
    for entrada in std::fs::read_dir(dir).expect("carpeta del frontend") {
        let ruta = entrada.expect("entrada").path();
        if ruta.is_dir() {
            claves_del_frontend(&ruta, claves);
            continue;
        }
        if !ruta.to_string_lossy().ends_with(".textos.ts") {
            continue;
        }
        let texto = std::fs::read_to_string(&ruta).expect("fichero de textos");
        for linea in texto.lines() {
            let linea = linea.trim_start();
            let Some(resto) = linea.strip_prefix('\'') else {
                continue;
            };
            let Some(fin) = resto.find("':") else {
                continue;
            };
            let clave = &resto[..fin];
            let valida = clave.contains('.')
                && clave.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.'
                });
            if valida {
                claves.insert(clave.to_string());
            }
        }
    }
}

#[tokio::test]
#[ignore = "QA-64: las claves de texto del frontend no están en los contenidos del servidor"]
async fn rn27_cada_clave_del_frontend_existe_en_el_servidor() {
    let Some(e) = preparar("textos").await else {
        return;
    };
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../frontend/src/app");
    let mut del_frontend = BTreeSet::new();
    claves_del_frontend(&raiz, &mut del_frontend);
    assert!(
        del_frontend.len() > 100,
        "solo se han encontrado {} claves en el frontend",
        del_frontend.len()
    );
    let en_bd: BTreeSet<String> = sqlx::query_scalar("SELECT clave FROM nucleo_contenido_texto")
        .fetch_all(&e.pool)
        .await
        .expect("claves de la BD")
        .into_iter()
        .collect();
    let faltan: Vec<&String> = del_frontend.difference(&en_bd).collect();
    assert!(
        faltan.is_empty(),
        "faltan {} de {} claves del frontend en los contenidos; las primeras: {:?}",
        faltan.len(),
        del_frontend.len(),
        faltan.iter().take(20).collect::<Vec<_>>()
    );
}
