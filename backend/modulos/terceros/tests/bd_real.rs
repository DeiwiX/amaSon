//! Tablas y datos iniciales de `terceros` contra una MariaDB real.
//!
//! Solo se ejecuta si existe la variable `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06).

use std::collections::BTreeSet;

use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::modulo::Modulo;
use nucleo::registro::RegistroModulos;
use terceros::ModuloTerceros;
use terceros::catalogo::CONCESIONES;

#[tokio::test]
async fn migra_y_siembra_permisos_y_concesiones() {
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

    let mut registro = RegistroModulos::new();
    registro.registrar(ident::ModuloIdent).expect("dependencia");
    registro.registrar(docs::ModuloDocs).expect("dependencia");
    registro.registrar(ModuloTerceros).expect("registro");
    let activos = registro
        .resolver(&[
            "ident".to_string(),
            "docs".to_string(),
            terceros::CODIGO.to_string(),
        ])
        .expect("resuelve");
    // Dos veces: las migraciones deben ser repetibles.
    bd::migrar(&pool, &activos).await.expect("migra");
    bd::migrar(&pool, &activos).await.expect("migra otra vez");

    // Están todas las tablas del módulo.
    let tablas: Vec<(String,)> = sqlx::query_as(
        "SELECT CAST(table_name AS CHAR) FROM information_schema.tables \
         WHERE table_schema = DATABASE() AND table_name LIKE 'terceros\\_%'",
    )
    .fetch_all(&pool)
    .await
    .expect("tablas");
    let esperadas: BTreeSet<String> = [
        "terceros_direccion",
        "terceros_solicitud",
        "terceros_solicitud_mensaje",
        "terceros_cliente",
        "terceros_cliente_direccion",
        "terceros_proveedor",
        "terceros_contacto",
    ]
    .iter()
    .map(|t| t.to_string())
    .collect();
    assert_eq!(
        tablas.into_iter().map(|t| t.0).collect::<BTreeSet<_>>(),
        esperadas
    );

    // Permisos sembrados = permisos que declara el módulo.
    let permisos: Vec<(String,)> =
        sqlx::query_as("SELECT codigo FROM ident_permiso WHERE modulo = 'terceros'")
            .fetch_all(&pool)
            .await
            .expect("permisos");
    let declarados: BTreeSet<_> = ModuloTerceros
        .descriptor()
        .permisos
        .iter()
        .map(|p| p.codigo.to_string())
        .collect();
    assert_eq!(
        permisos.into_iter().map(|p| p.0).collect::<BTreeSet<_>>(),
        declarados
    );

    // Concesiones sembradas = filas del módulo en la matriz aprobada (PI-67).
    let filas: Vec<(String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT r.codigo, p.codigo, d.codigo, CAST(rp.ambito AS CHAR) \
         FROM ident_rol_permiso rp \
         JOIN ident_rol r ON r.id = rp.rol_id \
         JOIN ident_permiso p ON p.id = rp.permiso_id \
         LEFT JOIN ident_departamento d ON d.id = rp.departamento_id \
         WHERE p.modulo = 'terceros'",
    )
    .fetch_all(&pool)
    .await
    .expect("concesiones");
    let en_bd: BTreeSet<_> = filas.into_iter().collect();
    let esperadas: BTreeSet<_> = CONCESIONES
        .iter()
        .map(|c| {
            (
                c.0.to_string(),
                c.1.to_string(),
                c.2.map(str::to_string),
                c.3.to_string(),
            )
        })
        .collect();
    assert_eq!(en_bd, esperadas);

    // Una sola solicitud pendiente por remitente (RF-98); resuelta la primera, cabe otra.
    let alta = "INSERT INTO terceros_solicitud (nombre, email, asunto, texto) \
                VALUES ('Comercio de prueba', 'prueba-solicitud@comercio.example', 'Hola', 'Texto')";
    sqlx::query("DELETE FROM terceros_solicitud WHERE email = 'prueba-solicitud@comercio.example'")
        .execute(&pool)
        .await
        .expect("limpieza");
    sqlx::query(alta).execute(&pool).await.expect("primera");
    assert!(sqlx::query(alta).execute(&pool).await.is_err());
    sqlx::query(
        "UPDATE terceros_solicitud SET estado = 'rechazada', revisada_en = UTC_TIMESTAMP(3) \
         WHERE email = 'prueba-solicitud@comercio.example'",
    )
    .execute(&pool)
    .await
    .expect("resolución");
    sqlx::query(alta).execute(&pool).await.expect("segunda");
    sqlx::query("DELETE FROM terceros_solicitud WHERE email = 'prueba-solicitud@comercio.example'")
        .execute(&pool)
        .await
        .expect("limpieza");
}
