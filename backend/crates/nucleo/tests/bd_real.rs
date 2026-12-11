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
