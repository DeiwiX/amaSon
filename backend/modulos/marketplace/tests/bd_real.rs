//! Datos iniciales de `marketplace` contra una MariaDB real, y las columnas que añade a pedidos y
//! catálogo (HU-18, HU-21).
//!
//! Solo se ejecuta si existe la variable `AMASON_BD_URL_PRUEBAS`.

use std::collections::BTreeSet;

use marketplace::ModuloMarketplace;
use marketplace::catalogo::CONCESIONES;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::modulo::Modulo;
use nucleo::registro::RegistroModulos;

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
    registro.registrar(notif::ModuloNotif).expect("dependencia");
    registro
        .registrar(terceros::ModuloTerceros)
        .expect("dependencia");
    registro
        .registrar(puntos::ModuloPuntos)
        .expect("dependencia");
    registro
        .registrar(catalogo::ModuloCatalogo)
        .expect("dependencia");
    registro
        .registrar(almacen::ModuloAlmacen)
        .expect("dependencia");
    registro
        .registrar(pedidos::ModuloPedidos)
        .expect("dependencia");
    registro
        .registrar(envios::ModuloEnvios)
        .expect("dependencia");
    registro
        .registrar(facturacion::ModuloFacturacion)
        .expect("dependencia");
    registro.registrar(ModuloMarketplace).expect("registro");
    let codigos: Vec<String> = [
        "ident",
        "docs",
        "notif",
        "terceros",
        "puntos",
        "catalogo",
        "almacen",
        "pedidos",
        "envios",
        "facturacion",
        marketplace::CODIGO,
    ]
    .iter()
    .map(|c| c.to_string())
    .collect();
    let activos = registro.resolver(&codigos).expect("resuelve");
    // Dos veces: las migraciones deben ser repetibles.
    bd::migrar(&pool, &activos).await.expect("migra");
    bd::migrar(&pool, &activos).await.expect("migra otra vez");

    // Sus tablas: los avisos de Logística ya atendidos (PI-122), los productos que proponen
    // los clientes (RF-146) y los pagos de prueba con Redsys (PI-59).
    let (tablas,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM information_schema.tables \
         WHERE table_schema = DATABASE() AND table_name LIKE 'marketplace\\_%'",
    )
    .fetch_one(&pool)
    .await
    .expect("tablas");
    assert_eq!(tablas, 3);

    // Canal «marketplace» en los pedidos y origen del stock en los artículos.
    let (canal,): (String,) = sqlx::query_as(
        "SELECT CAST(column_type AS CHAR) FROM information_schema.columns \
         WHERE table_schema = DATABASE() AND table_name = 'pedidos_pedido' \
         AND column_name = 'canal'",
    )
    .fetch_one(&pool)
    .await
    .expect("canal");
    assert!(canal.contains("'marketplace'"), "{canal}");
    let (origen, defecto): (String, Option<String>) = sqlx::query_as(
        "SELECT CAST(column_type AS CHAR), CAST(column_default AS CHAR) \
         FROM information_schema.columns WHERE table_schema = DATABASE() \
         AND table_name = 'catalogo_articulo' AND column_name = 'origen_stock'",
    )
    .fetch_one(&pool)
    .await
    .expect("origen_stock");
    assert_eq!(origen, "enum('almacen_propio','vendedor')");
    assert_eq!(defecto.as_deref(), Some("'almacen_propio'"));

    // Permisos sembrados = permisos que declara el módulo.
    let permisos: Vec<(String,)> =
        sqlx::query_as("SELECT codigo FROM ident_permiso WHERE modulo = 'marketplace'")
            .fetch_all(&pool)
            .await
            .expect("permisos");
    let declarados: BTreeSet<_> = ModuloMarketplace
        .descriptor()
        .permisos
        .iter()
        .map(|p| p.codigo.to_string())
        .collect();
    assert_eq!(
        permisos.into_iter().map(|p| p.0).collect::<BTreeSet<_>>(),
        declarados
    );

    // Concesiones sembradas = filas del módulo en la matriz.
    let filas: Vec<(String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT r.codigo, p.codigo, d.codigo, CAST(rp.ambito AS CHAR) \
         FROM ident_rol_permiso rp \
         JOIN ident_rol r ON r.id = rp.rol_id \
         JOIN ident_permiso p ON p.id = rp.permiso_id \
         LEFT JOIN ident_departamento d ON d.id = rp.departamento_id \
         WHERE p.modulo = 'marketplace'",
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
