//! Tablas y datos iniciales de `reparto` contra una MariaDB real.
//!
//! Solo se ejecuta si existe la variable `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06).

use std::collections::BTreeSet;

use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::modulo::Modulo;
use nucleo::registro::RegistroModulos;
use reparto::ModuloReparto;
use reparto::catalogo::CONCESIONES;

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
    registro
        .registrar(terceros::ModuloTerceros)
        .expect("dependencia");
    registro.registrar(notif::ModuloNotif).expect("dependencia");
    registro.registrar(rrhh::ModuloRrhh).expect("dependencia");
    registro
        .registrar(puntos::ModuloPuntos)
        .expect("dependencia");
    registro.registrar(flota::ModuloFlota).expect("dependencia");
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
    registro.registrar(ModuloReparto).expect("registro");
    let activos = registro
        .resolver(
            &[
                "ident", "docs", "terceros", "notif", "rrhh", "puntos", "flota", "catalogo",
                "almacen", "pedidos", "envios", "reparto",
            ]
            .map(str::to_string),
        )
        .expect("resuelve");
    // Dos veces: las migraciones deben ser repetibles.
    bd::migrar(&pool, &activos).await.expect("migra");
    bd::migrar(&pool, &activos).await.expect("migra otra vez");

    // Están todas las tablas del módulo.
    let tablas: Vec<(String,)> = sqlx::query_as(
        "SELECT CAST(table_name AS CHAR) FROM information_schema.tables \
         WHERE table_schema = DATABASE() AND table_name LIKE 'reparto\\_%'",
    )
    .fetch_all(&pool)
    .await
    .expect("tablas");
    let esperadas: BTreeSet<String> = [
        "reparto_alerta",
        "reparto_codigo_postal",
        "reparto_contador_servicio",
        "reparto_decision",
        "reparto_intento",
        "reparto_lectura",
        "reparto_mensaje",
        "reparto_parada",
        "reparto_parada_paquete",
        "reparto_pausa",
        "reparto_posicion",
        "reparto_prueba_entrega",
        "reparto_ruta",
        "reparto_servicio",
        "reparto_zona",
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
        sqlx::query_as("SELECT codigo FROM ident_permiso WHERE modulo = 'reparto'")
            .fetch_all(&pool)
            .await
            .expect("permisos");
    let declarados: BTreeSet<_> = ModuloReparto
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
         WHERE p.modulo = 'reparto'",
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

    // Zonas de prueba de Málaga con sus códigos postales (RF-06, D-13).
    let (zonas, sin_zona): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM reparto_zona WHERE codigo LIKE 'MLG-%'), \
                (SELECT COUNT(*) FROM reparto_codigo_postal WHERE codigo_postal LIKE '290%' \
                   AND zona_id IS NULL)",
    )
    .fetch_one(&pool)
    .await
    .expect("zonas");
    assert_eq!((zonas, sin_zona), (6, 0));
    // Parámetros del reparto y del simulador.
    let (parametros,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_parametro WHERE clave LIKE 'reparto.%' OR clave LIKE 'simulador.%'",
    )
    .fetch_one(&pool)
    .await
    .expect("parámetros");
    assert!(parametros >= 16, "{parametros}");
}
