//! Tablas y datos iniciales de `almacen` contra una MariaDB real.
//!
//! Solo se ejecuta si existe la variable `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06).

use std::collections::BTreeSet;

use almacen::ModuloAlmacen;
use almacen::catalogo::CONCESIONES;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::modulo::Modulo;
use nucleo::registro::RegistroModulos;

#[tokio::test]
async fn migra_y_siembra_parametro_permisos_y_concesiones() {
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
    registro
        .registrar(terceros::ModuloTerceros)
        .expect("dependencia");
    registro.registrar(notif::ModuloNotif).expect("dependencia");
    registro
        .registrar(catalogo::ModuloCatalogo)
        .expect("dependencia");
    registro.registrar(ModuloAlmacen).expect("registro");
    let activos = registro
        .resolver(&[
            "ident".to_string(),
            "docs".to_string(),
            "terceros".to_string(),
            "notif".to_string(),
            catalogo::CODIGO.to_string(),
            almacen::CODIGO.to_string(),
        ])
        .expect("resuelve");
    // Dos veces: las migraciones deben ser repetibles.
    bd::migrar(&pool, &activos).await.expect("migra");
    bd::migrar(&pool, &activos).await.expect("migra otra vez");

    // Están todas las tablas del módulo.
    let tablas: Vec<(String,)> = sqlx::query_as(
        "SELECT CAST(table_name AS CHAR) FROM information_schema.tables \
         WHERE table_schema = DATABASE() AND table_name LIKE 'almacen\\_%'",
    )
    .fetch_all(&pool)
    .await
    .expect("tablas");
    let esperadas: BTreeSet<String> = [
        "almacen_almacen",
        "almacen_ubicacion",
        "almacen_existencia",
        "almacen_movimiento",
        "almacen_alerta_stock",
        // Reservas de los pedidos del Marketplace [PROVISIONAL · PI-120].
        "almacen_reserva",
    ]
    .iter()
    .map(|t| t.to_string())
    .collect();
    assert_eq!(
        tablas.into_iter().map(|t| t.0).collect::<BTreeSet<_>>(),
        esperadas
    );

    // Parámetro del umbral de existencias bajas (PI-100).
    let (valor,): (String,) =
        sqlx::query_as("SELECT valor FROM nucleo_parametro WHERE clave = 'stock.minimo_defecto'")
            .fetch_one(&pool)
            .await
            .expect("parámetro");
    assert!(valor.parse::<u32>().is_ok(), "{valor}");

    // Permisos sembrados = permisos que declara el módulo.
    let permisos: Vec<(String,)> =
        sqlx::query_as("SELECT codigo FROM ident_permiso WHERE modulo = 'almacen'")
            .fetch_all(&pool)
            .await
            .expect("permisos");
    let declarados: BTreeSet<_> = ModuloAlmacen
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
         WHERE p.modulo = 'almacen'",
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
}
