//! Pruebas de integración contra una MariaDB real.
//!
//! Solo se ejecutan si existe la variable `AMASON_BD_URL_PRUEBAS` (CI la define; en local, ver
//! `backend/README.md`). Sin ella, las pruebas terminan sin hacer nada.

use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::modulo::{DescriptorModulo, Modulo};
use nucleo::registro::RegistroModulos;
use nucleo::version::Version;

struct Falso(&'static str);
impl Modulo for Falso {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: self.0,
            nombre: "Módulo de prueba",
            version: Version::new(1, 0, 0),
            dependencias: vec![],
            permisos: vec![],
        }
    }
}

#[tokio::test]
async fn migra_y_guarda_estado_sin_perder_filas() {
    let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") else {
        eprintln!("AMASON_BD_URL_PRUEBAS no definida: prueba omitida");
        return;
    };
    let pool = bd::crear_pool(&ConfigBd {
        url,
        max_conexiones: 2,
        segundos_espera: 5,
    })
    .expect("pool");
    bd::comprobar(&pool).await.expect("la BD responde");

    let mut registro = RegistroModulos::new();
    registro.registrar(Falso("prueba_a")).expect("registro");
    registro.registrar(Falso("prueba_b")).expect("registro");

    // Dos veces: las migraciones deben ser repetibles.
    let ambos = registro
        .resolver(&["prueba_a".into(), "prueba_b".into()])
        .expect("resuelve");
    bd::migrar(&pool, &ambos).await.expect("migra");
    bd::migrar(&pool, &ambos).await.expect("migra otra vez");
    bd::guardar_estado_modulos(&pool, &registro.registrados(), &ambos)
        .await
        .expect("guarda");

    // Desactivar un módulo no borra su fila: solo cambia `activo` (RNF-08).
    let solo_a = registro.resolver(&["prueba_a".into()]).expect("resuelve");
    bd::guardar_estado_modulos(&pool, &registro.registrados(), &solo_a)
        .await
        .expect("guarda");

    let filas: Vec<(String, bool)> = sqlx::query_as(
        "SELECT codigo, activo FROM nucleo_modulo WHERE codigo LIKE 'prueba\\_%' ORDER BY codigo",
    )
    .fetch_all(&pool)
    .await
    .expect("consulta");
    assert_eq!(
        filas,
        vec![
            ("prueba_a".to_string(), true),
            ("prueba_b".to_string(), false)
        ]
    );

    sqlx::query("DELETE FROM nucleo_modulo WHERE codigo LIKE 'prueba\\_%'")
        .execute(&pool)
        .await
        .expect("limpieza");
}

/// Todas las conexiones del pool trabajan en modo estricto y con la collation de las tablas,
/// tenga el servidor la configuración que tenga (RNF-08).
#[tokio::test]
async fn cada_conexion_es_estricta() {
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

    // Tres conexiones distintas a la vez: no vale con que lo sea la primera.
    let mut conexiones = Vec::new();
    for _ in 0..3 {
        conexiones.push(pool.acquire().await.expect("conexión"));
    }
    for conexion in &mut conexiones {
        let (modo, collation): (String, String) = sqlx::query_as(
            "SELECT CAST(@@SESSION.sql_mode AS CHAR), CAST(@@collation_connection AS CHAR)",
        )
        .fetch_one(&mut **conexion)
        .await
        .expect("modo de la sesión");
        assert!(modo.split(',').any(|m| m == "STRICT_ALL_TABLES"), "{modo}");
        assert_eq!(collation, "utf8mb4_unicode_ci");
    }

    // Un texto que no cabe y un número fuera de rango dan error; no se guardan recortados.
    let conexion = &mut conexiones[0];
    sqlx::query(
        "CREATE TEMPORARY TABLE prueba_estricto (texto VARCHAR(5) NOT NULL, n TINYINT UNSIGNED)",
    )
    .execute(&mut **conexion)
    .await
    .expect("tabla temporal");
    let largo = sqlx::query("INSERT INTO prueba_estricto (texto) VALUES ('demasiado largo')")
        .execute(&mut **conexion)
        .await;
    assert!(largo.is_err(), "el texto largo se ha recortado");
    let rango = sqlx::query("INSERT INTO prueba_estricto (texto, n) VALUES ('bien', 300)")
        .execute(&mut **conexion)
        .await;
    assert!(rango.is_err(), "el número fuera de rango se ha ajustado");
    let (filas,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM prueba_estricto")
        .fetch_one(&mut **conexion)
        .await
        .expect("cuenta");
    assert_eq!(filas, 0);
}
