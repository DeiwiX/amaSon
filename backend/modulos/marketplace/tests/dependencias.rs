//! El Marketplace no lee tablas de otros módulos (T-MKT-C03; ADR-0001, ADR-0015)
//! **[PROPUESTA · RL2]**. No necesita BD: revisa el SQL del código fuente del módulo.

use std::fs;
use std::path::Path;

/// Prefijos de las tablas de los módulos de los que depende el Marketplace.
const AJENAS: [&str; 8] = [
    "ident_",
    "terceros_",
    "catalogo_",
    "almacen_",
    "pedidos_",
    "envios_",
    "facturacion_",
    "notif_",
];

/// Palabras que marcan una cadena como SQL.
const SQL: [&str; 6] = [
    "SELECT ", "INSERT ", "UPDATE ", "DELETE ", " FROM ", " JOIN ",
];

/// Cadenas literales de un fichero de Rust (sin contar las de los comentarios).
fn cadenas(codigo: &str) -> Vec<String> {
    let mut cadenas = Vec::new();
    for linea in codigo.lines() {
        let linea = linea.trim_start();
        if linea.starts_with("//") {
            continue;
        }
        let partes: Vec<&str> = linea.split('"').collect();
        for (i, parte) in partes.iter().enumerate() {
            if i % 2 == 1 {
                cadenas.push((*parte).to_string());
            }
        }
    }
    cadenas
}

// T-MKT-C03.
#[test]
fn adr0015_el_sql_del_marketplace_solo_usa_sus_tablas() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut revisados = 0;
    for entrada in fs::read_dir(&src).expect("carpeta src") {
        let ruta = entrada.expect("fichero").path();
        if ruta.extension().is_none_or(|x| x != "rs") {
            continue;
        }
        let codigo = fs::read_to_string(&ruta).expect("código");
        revisados += 1;
        for cadena in cadenas(&codigo) {
            let mayusculas = cadena.to_uppercase();
            if !SQL.iter().any(|p| mayusculas.contains(p)) {
                continue;
            }
            for ajena in AJENAS {
                assert!(
                    !cadena.contains(ajena),
                    "{}: el SQL «{cadena}» usa una tabla de otro módulo ({ajena}*); \
                     debe ir por su `interfaz`",
                    ruta.display()
                );
            }
        }
    }
    assert!(revisados >= 5, "solo se han revisado {revisados} ficheros");
}
