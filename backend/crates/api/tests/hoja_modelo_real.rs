//! Bloque 1 de la hoja del cliente (21 dic 2026): el modelo de datos de bases, camiones, rutas
//! fijas, puntos de entrega, servicios y pedidos, comprobado directamente en la base de datos.
//!
//! Comprueba lo que tiene que garantizar la propia BD, sin pasar por la API: tipo del camión
//! restringido, claves ajenas a la base y a la ruta, relación N:M de rutas y puntos, clave
//! compuesta de los servicios con numeración por punto, pedido con punto de origen y de destino,
//! códigos únicos y contadores de los puntos mantenidos por disparadores (casos T-HOJA-M01..M09
//! de `pruebas/informes/2026-12-21-hoja-bloques.md`).
//! Requisitos: RF-44, RF-58, RF-64, RN-22, RNF-08, PI-24, PI-34.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06) con el prefijo
//! `HJM`, que se borran al empezar y al terminar.

mod qa_comun;

use qa_comun::{Entorno, preparar};
use sqlx::MySqlPool;

/// Error de MariaDB de una sentencia que tenía que fallar.
fn codigo_error(r: Result<sqlx::mysql::MySqlQueryResult, sqlx::Error>) -> String {
    match r {
        Ok(_) => panic!("la sentencia tenía que fallar"),
        Err(sqlx::Error::Database(e)) => e
            .try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>()
            .map(|m| m.number().to_string())
            .unwrap_or_else(|| e.message().to_string()),
        Err(otro) => panic!("error inesperado: {otro}"),
    }
}

async fn ejecutar(pool: &MySqlPool, sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_string()))
        .execute(pool)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"));
}

async fn uno(pool: &MySqlPool, sql: &str) -> i64 {
    sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(sql.to_string()))
        .fetch_one(pool)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"))
}

async fn id_de(pool: &MySqlPool, sql: &str) -> u64 {
    sqlx::query_scalar::<_, u64>(sqlx::AssertSqlSafe(sql.to_string()))
        .fetch_one(pool)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"))
}

async fn limpiar(pool: &MySqlPool) {
    // Los servicios se borran por id de punto: una sentencia que lea puntos_punto no puede
    // disparar los disparadores que lo actualizan (error 1442 de MariaDB).
    let puntos: Vec<u64> =
        sqlx::query_scalar("SELECT id FROM puntos_punto WHERE codigo LIKE 'HJM%'")
            .fetch_all(pool)
            .await
            .expect("puntos de la prueba");
    for p in puntos {
        sqlx::query("DELETE FROM reparto_servicio WHERE punto_id = ?")
            .bind(p)
            .execute(pool)
            .await
            .expect("servicios");
    }
    for sql in [
        "DELETE FROM envios_entrega_punto WHERE nombre LIKE 'HJM%'",
        "DELETE e FROM envios_orden_evento e JOIN envios_orden o ON o.id = e.orden_id \
         WHERE o.codigo LIKE 'HJM%'",
        "DELETE FROM envios_orden WHERE codigo LIKE 'HJM%'",
        "UPDATE flota_vehiculo SET ruta_fija_id = NULL WHERE matricula LIKE 'HJM%'",
        "DELETE FROM flota_ruta_fija WHERE codigo LIKE 'HJM%'",
        "DELETE FROM flota_vehiculo WHERE matricula LIKE 'HJM%'",
        "DELETE FROM flota_base WHERE codigo LIKE 'HJM%'",
        "DELETE FROM puntos_punto WHERE codigo LIKE 'HJM%'",
        "DELETE FROM terceros_solicitud WHERE nombre LIKE 'HJM%'",
        "DELETE FROM terceros_direccion WHERE linea1 LIKE 'HJM%'",
    ] {
        ejecutar(pool, sql).await;
    }
}

/// Crea un punto de entrega ficticio con su dirección y su solicitud y devuelve su id.
async fn punto(pool: &MySqlPool, n: u32) -> u64 {
    let direccion = sqlx::query(
        "INSERT INTO terceros_direccion (linea1, codigo_postal, localidad, provincia) \
         VALUES (?, '29001', 'Málaga', 'Málaga')",
    )
    .bind(format!("HJM calle {n}"))
    .execute(pool)
    .await
    .expect("dirección")
    .last_insert_id();
    let solicitud = sqlx::query("INSERT INTO terceros_solicitud (nombre, email) VALUES (?, ?)")
        .bind(format!("HJM comercio {n}"))
        .bind(format!("hjm{n}@comercio.example"))
        .execute(pool)
        .await
        .expect("solicitud")
        .last_insert_id();
    sqlx::query(
        "INSERT INTO puntos_punto (codigo, nombre_comercio, documento_fiscal, email, direccion_id, \
         solicitud_id, capacidad_maxima, moneda) VALUES (?, ?, ?, ?, ?, ?, 20, 'EUR')",
    )
    .bind(format!("HJM-P{n}"))
    .bind(format!("HJM comercio {n}"))
    .bind(format!("B9999000{n}"))
    .bind(format!("hjm{n}@comercio.example"))
    .bind(direccion)
    .bind(solicitud)
    .execute(pool)
    .await
    .expect("punto")
    .last_insert_id()
}

/// Inserta una orden de envío (el «pedido» de Logística) con los puntos indicados: un envío
/// directo que el cliente deja en un punto para que llegue a otro.
async fn pedido(
    pool: &MySqlPool,
    codigo: &str,
    origen: Option<u64>,
    destino: Option<u64>,
) -> Result<sqlx::mysql::MySqlQueryResult, sqlx::Error> {
    sqlx::query(
        "INSERT INTO envios_orden (codigo, pedido_codigo, tipo, origen, unidades, destinatario, \
         linea1, codigo_postal, localidad, provincia, plazo_entrega, punto_origen_id, \
         punto_destino_id) VALUES (?, ?, 'directo', 'cliente', 1, 'HJM destinatario', 'HJM calle', \
         '29001', 'Málaga', 'Málaga', CURRENT_DATE, ?, ?)",
    )
    .bind(codigo)
    .bind(codigo)
    .bind(origen)
    .bind(destino)
    .execute(pool)
    .await
}

async fn contadores(pool: &MySqlPool, punto: u64) -> (u32, u32, u32) {
    sqlx::query_as(
        "SELECT contador_servicios, contador_entregados, contador_recogidos \
         FROM puntos_punto WHERE id = ?",
    )
    .bind(punto)
    .fetch_one(pool)
    .await
    .expect("contadores")
}

#[tokio::test]
async fn el_modelo_de_la_hoja_lo_garantiza_la_base_de_datos() {
    let Some(e): Option<Entorno> = preparar("hojamodelo").await else {
        return;
    };
    let pool = &e.pool;
    limpiar(pool).await;

    let p1 = punto(pool, 1).await;
    let p2 = punto(pool, 2).await;
    let p3 = punto(pool, 3).await;

    // --- T-HOJA-M01 · Base con código único; MLG existe desde la migración.
    assert_eq!(
        uno(pool, "SELECT COUNT(*) FROM flota_base WHERE codigo = 'MLG'").await,
        1
    );
    ejecutar(
        pool,
        "INSERT INTO flota_base (codigo, nombre) VALUES ('HJMA', 'HJM base A'), ('HJMB', 'HJM base B')",
    )
    .await;
    let r = sqlx::query("INSERT INTO flota_base (codigo, nombre) VALUES ('HJMA', 'repetida')")
        .execute(pool)
        .await;
    assert_eq!(codigo_error(r), "1062", "código de base repetido");
    let r = sqlx::query("INSERT INTO flota_base (codigo, nombre) VALUES ('hj m', 'mal')")
        .execute(pool)
        .await;
    assert_eq!(
        codigo_error(r),
        "4025",
        "código de base con formato no válido"
    );

    // --- T-HOJA-M02 · Camión: tipo solo furgoneta o monovolumen y base que exista.
    ejecutar(
        pool,
        "INSERT INTO flota_vehiculo (matricula, tipo, base) VALUES ('HJM0001', 'furgoneta', 'HJMA'), \
         ('HJM0002', 'monovolumen', 'HJMA')",
    )
    .await;
    let r = sqlx::query(
        "INSERT INTO flota_vehiculo (matricula, tipo, base) VALUES ('HJM0003', 'camion', 'HJMA')",
    )
    .execute(pool)
    .await;
    assert_eq!(codigo_error(r), "1265", "tipo de camión no admitido");
    let r = sqlx::query("UPDATE flota_vehiculo SET tipo = 'trailer' WHERE matricula = 'HJM0001'")
        .execute(pool)
        .await;
    assert_eq!(codigo_error(r), "1265", "cambiar a un tipo no admitido");
    let r = sqlx::query(
        "INSERT INTO flota_vehiculo (matricula, tipo, base) VALUES ('HJM0004', 'furgoneta', 'NOEXISTE')",
    )
    .execute(pool)
    .await;
    assert_eq!(codigo_error(r), "1452", "base que no existe");
    let r = sqlx::query("DELETE FROM flota_base WHERE codigo = 'HJMA'")
        .execute(pool)
        .await;
    assert_eq!(codigo_error(r), "1451", "no se borra una base con camiones");

    // --- T-HOJA-M03 · Ruta fija con código único y N:M con los puntos.
    ejecutar(
        pool,
        "INSERT INTO flota_ruta_fija (codigo, nombre, base) VALUES ('HJM-R1', 'HJM ruta 1', 'HJMA'), \
         ('HJM-R2', 'HJM ruta 2', 'HJMA')",
    )
    .await;
    let r1 = id_de(
        pool,
        "SELECT id FROM flota_ruta_fija WHERE codigo = 'HJM-R1'",
    )
    .await;
    let r2 = id_de(
        pool,
        "SELECT id FROM flota_ruta_fija WHERE codigo = 'HJM-R2'",
    )
    .await;
    let r = sqlx::query(
        "INSERT INTO flota_ruta_fija (codigo, nombre, base) VALUES ('HJM-R1', 'repetida', 'HJMA')",
    )
    .execute(pool)
    .await;
    assert_eq!(codigo_error(r), "1062", "código de ruta repetido");
    let r = sqlx::query("UPDATE puntos_punto SET codigo = 'HJM-P1' WHERE id = ?")
        .bind(p2)
        .execute(pool)
        .await;
    assert_eq!(codigo_error(r), "1062", "código de punto repetido");
    // La ruta 1 pasa por P1 y P2; la ruta 2 por P2 y P3: P2 está en dos rutas.
    for (ruta, punto, orden) in [(r1, p1, 1), (r1, p2, 2), (r2, p2, 1), (r2, p3, 2)] {
        sqlx::query(
            "INSERT INTO flota_ruta_fija_punto (ruta_fija_id, punto_id, orden) VALUES (?, ?, ?)",
        )
        .bind(ruta)
        .bind(punto)
        .bind(orden)
        .execute(pool)
        .await
        .expect("punto en ruta");
    }
    assert_eq!(
        uno(
            pool,
            &format!("SELECT COUNT(*) FROM flota_ruta_fija_punto WHERE punto_id = {p2}")
        )
        .await,
        2,
        "un punto puede estar en varias rutas"
    );
    let r = sqlx::query(
        "INSERT INTO flota_ruta_fija_punto (ruta_fija_id, punto_id, orden) VALUES (?, ?, 9)",
    )
    .bind(r1)
    .bind(p1)
    .execute(pool)
    .await;
    assert_eq!(
        codigo_error(r),
        "1062",
        "el mismo punto dos veces en la ruta"
    );
    let r = sqlx::query(
        "INSERT INTO flota_ruta_fija_punto (ruta_fija_id, punto_id, orden) VALUES (?, ?, 1)",
    )
    .bind(r1)
    .bind(p3)
    .execute(pool)
    .await;
    assert_eq!(codigo_error(r), "1062", "dos puntos en la misma posición");
    let r = sqlx::query("DELETE FROM puntos_punto WHERE id = ?")
        .bind(p2)
        .execute(pool)
        .await;
    assert_eq!(
        codigo_error(r),
        "1451",
        "no se borra un punto que está en una ruta"
    );

    // --- T-HOJA-M04 · El camión va a UNA ruta fija que exista; no se borra la ruta con camiones.
    sqlx::query("UPDATE flota_vehiculo SET ruta_fija_id = ? WHERE matricula = 'HJM0001'")
        .bind(r1)
        .execute(pool)
        .await
        .expect("ruta del camión");
    let r = sqlx::query(
        "UPDATE flota_vehiculo SET ruta_fija_id = 999999999 WHERE matricula = 'HJM0002'",
    )
    .execute(pool)
    .await;
    assert_eq!(codigo_error(r), "1452", "ruta que no existe");
    let r = sqlx::query("DELETE FROM flota_ruta_fija WHERE id = ?")
        .bind(r1)
        .execute(pool)
        .await;
    assert_eq!(codigo_error(r), "1451", "no se borra una ruta con camiones");
    // Sin camiones, la ruta se borra con sus puntos (CASCADE dentro de flota).
    sqlx::query("DELETE FROM flota_ruta_fija WHERE id = ?")
        .bind(r2)
        .execute(pool)
        .await
        .expect("borra la ruta 2");
    assert_eq!(
        uno(
            pool,
            &format!("SELECT COUNT(*) FROM flota_ruta_fija_punto WHERE ruta_fija_id = {r2}")
        )
        .await,
        0,
        "la ruta borrada no deja puntos huérfanos"
    );

    // --- T-HOJA-M05 · Servicios con clave (punto, código) numerados en cada punto.
    let v1 = id_de(
        pool,
        "SELECT id FROM flota_vehiculo WHERE matricula = 'HJM0001'",
    )
    .await;
    for p in [p1, p1, p2] {
        sqlx::query(
            "INSERT INTO reparto_servicio (punto_id, codigo, fecha, vehiculo_id, ruta_fija_id) \
             VALUES (?, 0, CURRENT_DATE, ?, ?)",
        )
        .bind(p)
        .bind(v1)
        .bind(r1)
        .execute(pool)
        .await
        .expect("servicio");
    }
    let codigos: Vec<(u64, u32)> = sqlx::query_as(
        "SELECT punto_id, codigo FROM reparto_servicio WHERE punto_id IN (?, ?) \
         ORDER BY punto_id, codigo",
    )
    .bind(p1)
    .bind(p2)
    .fetch_all(pool)
    .await
    .expect("códigos");
    assert_eq!(
        codigos,
        vec![(p1, 1), (p1, 2), (p2, 1)],
        "el servicio 1 existe en el punto 1 y en el 2 sin chocar"
    );
    let r = sqlx::query(
        "INSERT INTO reparto_servicio (punto_id, codigo, fecha, vehiculo_id) \
         VALUES (?, 1, CURRENT_DATE, ?)",
    )
    .bind(p1)
    .bind(v1)
    .execute(pool)
    .await;
    assert_eq!(
        codigo_error(r),
        "1062",
        "código repetido dentro del mismo punto"
    );
    let r = sqlx::query(
        "INSERT INTO reparto_servicio (punto_id, codigo, fecha, vehiculo_id) \
         VALUES (?, 0, CURRENT_DATE, 999999999)",
    )
    .bind(p3)
    .execute(pool)
    .await;
    assert_eq!(
        codigo_error(r),
        "1452",
        "servicio de un camión que no existe"
    );

    // --- T-HOJA-M06 · Pedido con punto de origen y de destino (dos claves ajenas).
    pedido(pool, "HJM-ENV-1", Some(p1), Some(p2))
        .await
        .expect("pedido de P1 a P2");
    let r = pedido(pool, "HJM-ENV-2", Some(p3), Some(p3)).await;
    assert_eq!(
        codigo_error(r),
        "4025",
        "origen y destino no pueden ser el mismo punto"
    );
    let r = pedido(pool, "HJM-ENV-3", Some(999_999_999), Some(p2)).await;
    assert_eq!(codigo_error(r), "1452", "punto de origen que no existe");
    let r = sqlx::query("DELETE FROM puntos_punto WHERE id = ?")
        .bind(p1)
        .execute(pool)
        .await;
    assert_eq!(
        codigo_error(r),
        "1451",
        "no se borra un punto con pedidos o servicios"
    );

    // --- T-HOJA-M07 · Contadores de servicios al día con los disparadores.
    assert_eq!(contadores(pool, p1).await.0, 2);
    assert_eq!(contadores(pool, p2).await.0, 1);
    assert_eq!(contadores(pool, p3).await.0, 0);
    sqlx::query("DELETE FROM reparto_servicio WHERE punto_id = ? AND codigo = 2")
        .bind(p1)
        .execute(pool)
        .await
        .expect("borra un servicio");
    assert_eq!(contadores(pool, p1).await.0, 1, "al borrar resta");

    // --- T-HOJA-M08 · Entregados y recogidos al día con los disparadores.
    let orden = id_de(
        pool,
        "SELECT id FROM envios_orden WHERE codigo = 'HJM-ENV-1'",
    )
    .await;
    for estado in [
        "recogida",
        "en_transito",
        "en_reparto",
        "en_punto",
        "en_punto",
    ] {
        sqlx::query("INSERT INTO envios_orden_evento (orden_id, estado) VALUES (?, ?)")
            .bind(orden)
            .bind(estado)
            .execute(pool)
            .await
            .expect("evento");
    }
    assert_eq!(
        contadores(pool, p1).await,
        (1, 0, 1),
        "recogido en su origen"
    );
    assert_eq!(
        contadores(pool, p2).await,
        (1, 1, 0),
        "entregado en su destino una sola vez aunque el estado se repita"
    );
    sqlx::query(
        "INSERT INTO envios_entrega_punto (orden_id, punto_id, nombre, documento, firma) \
         VALUES (?, ?, 'HJM cliente', '12345678Z', 'data:image/png;base64,AA==')",
    )
    .bind(orden)
    .bind(p2)
    .execute(pool)
    .await
    .expect("recogida del cliente");
    assert_eq!(
        contadores(pool, p2).await,
        (1, 1, 1),
        "el cliente lo recoge en el punto"
    );
    ejecutar(
        pool,
        "DELETE FROM envios_entrega_punto WHERE nombre LIKE 'HJM%'",
    )
    .await;
    assert_eq!(
        contadores(pool, p2).await,
        (1, 1, 0),
        "al borrar la recogida resta"
    );

    // --- T-HOJA-M09 · Los contadores cuadran con un recuento desde cero en todos los puntos.
    let descuadres = uno(
        pool,
        "SELECT COUNT(*) FROM puntos_punto p WHERE p.contador_servicios <> \
           (SELECT COUNT(*) FROM reparto_servicio s WHERE s.punto_id = p.id) \
         OR p.contador_entregados <> (SELECT COUNT(DISTINCT e.orden_id) FROM envios_orden_evento e \
           JOIN envios_orden o ON o.id = e.orden_id WHERE o.punto_destino_id = p.id AND e.estado = 'en_punto') \
         OR p.contador_recogidos <> (SELECT COUNT(*) FROM envios_entrega_punto r WHERE r.punto_id = p.id) \
           + (SELECT COUNT(DISTINCT e.orden_id) FROM envios_orden_evento e \
           JOIN envios_orden o ON o.id = e.orden_id WHERE o.punto_origen_id = p.id AND e.estado = 'recogida')",
    )
    .await;
    assert_eq!(
        descuadres, 0,
        "ningún punto con los contadores descuadrados"
    );

    limpiar(pool).await;
}
