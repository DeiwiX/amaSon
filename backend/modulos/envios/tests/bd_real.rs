//! Tablas y datos iniciales de `envios` contra una MariaDB real.
//!
//! Solo se ejecuta si existe la variable `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06).

use std::collections::BTreeSet;

use envios::ModuloEnvios;
use envios::catalogo::CONCESIONES;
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
    registro.registrar(notif::ModuloNotif).expect("dependencia");
    registro
        .registrar(catalogo::ModuloCatalogo)
        .expect("dependencia");
    registro
        .registrar(almacen::ModuloAlmacen)
        .expect("dependencia");
    registro
        .registrar(pedidos::ModuloPedidos)
        .expect("dependencia");
    registro.registrar(ModuloEnvios).expect("registro");
    let activos = registro
        .resolver(&[
            "ident".to_string(),
            "docs".to_string(),
            "notif".to_string(),
            "terceros".to_string(),
            "notif".to_string(),
            "puntos".to_string(),
            catalogo::CODIGO.to_string(),
            "almacen".to_string(),
            pedidos::CODIGO.to_string(),
            envios::CODIGO.to_string(),
        ])
        .expect("resuelve");
    // Dos veces: las migraciones deben ser repetibles.
    bd::migrar(&pool, &activos).await.expect("migra");
    bd::migrar(&pool, &activos).await.expect("migra otra vez");

    // Están todas las tablas del módulo.
    let tablas: Vec<(String,)> = sqlx::query_as(
        "SELECT CAST(table_name AS CHAR) FROM information_schema.tables \
         WHERE table_schema = DATABASE() AND table_name LIKE 'envios\\_%'",
    )
    .fetch_all(&pool)
    .await
    .expect("tablas");
    let esperadas: BTreeSet<String> = [
        "envios_aviso",
        "envios_cancelacion",
        "envios_credencial_api",
        "envios_envio",
        "envios_entrega_punto",
        "envios_estado",
        "envios_evento",
        "envios_orden",
        "envios_orden_evento",
        "envios_orden_recogida",
        "envios_paquete",
        "envios_tarifa",
        "envios_tipo_paquete",
    ]
    .iter()
    .map(|t| t.to_string())
    .collect();
    assert_eq!(
        tablas.into_iter().map(|t| t.0).collect::<BTreeSet<_>>(),
        esperadas
    );

    // Estados de envíos y paquetes: los mismos que los de las órdenes de envío (PI-12, ADR-0023).
    let estados: Vec<(String,)> = sqlx::query_as("SELECT codigo FROM envios_estado ORDER BY orden")
        .fetch_all(&pool)
        .await
        .expect("estados");
    assert_eq!(
        estados.into_iter().map(|e| e.0).collect::<Vec<_>>(),
        [
            "recibida",
            "en_preparacion",
            "recogida_pendiente",
            "recogida",
            "en_transito",
            "en_reparto",
            "en_punto",
            "entregada",
            "en_centro",
            "devuelta",
            "incidencia",
            "cancelada",
        ]
    );
    let (tarifas,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM envios_tarifa")
        .fetch_one(&pool)
        .await
        .expect("tarifas");
    assert!(tarifas >= 6);

    // Permisos sembrados = permisos que declara el módulo.
    let permisos: Vec<(String,)> =
        sqlx::query_as("SELECT codigo FROM ident_permiso WHERE modulo = 'envios'")
            .fetch_all(&pool)
            .await
            .expect("permisos");
    let declarados: BTreeSet<_> = ModuloEnvios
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
         WHERE p.modulo = 'envios'",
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
