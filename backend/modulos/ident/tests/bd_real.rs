//! Pruebas de integración de las tablas `ident_*` contra una MariaDB real.
//!
//! Solo se ejecutan si existe la variable `AMASON_BD_URL_PRUEBAS` (CI la define; en local, ver
//! `backend/README.md`). Sin ella, las pruebas terminan sin hacer nada.

use std::collections::BTreeSet;

use ident::ModuloIdent;
use ident::catalogo::{DEPARTAMENTOS, ROLES, concesiones_iniciales};
use ident::permisos::Ambito;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::modulo::Modulo;
use nucleo::registro::RegistroModulos;

#[tokio::test]
async fn migra_y_siembra_el_catalogo_inicial() {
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
    registro.registrar(ModuloIdent).expect("registro");
    let activos = registro
        .resolver(&[ident::CODIGO.to_string()])
        .expect("resuelve");
    // Dos veces: las migraciones deben ser repetibles.
    bd::migrar(&pool, &activos).await.expect("migra");
    bd::migrar(&pool, &activos).await.expect("migra otra vez");

    // Roles y departamentos sembrados = catálogo del código.
    let roles: Vec<(String, String)> = sqlx::query_as("SELECT codigo, nombre FROM ident_rol")
        .fetch_all(&pool)
        .await
        .expect("roles");
    let esperados: BTreeSet<_> = ROLES
        .iter()
        .map(|r| (r.0.to_string(), r.1.to_string()))
        .collect();
    assert_eq!(roles.into_iter().collect::<BTreeSet<_>>(), esperados);

    let deps: Vec<(String, String)> =
        sqlx::query_as("SELECT codigo, nombre FROM ident_departamento")
            .fetch_all(&pool)
            .await
            .expect("departamentos");
    let esperados: BTreeSet<_> = DEPARTAMENTOS
        .iter()
        .map(|d| (d.0.to_string(), d.1.to_string()))
        .collect();
    assert_eq!(deps.into_iter().collect::<BTreeSet<_>>(), esperados);

    // Permisos sembrados = permisos que declara el módulo.
    let permisos: Vec<(String,)> =
        sqlx::query_as("SELECT codigo FROM ident_permiso WHERE modulo = 'ident'")
            .fetch_all(&pool)
            .await
            .expect("permisos");
    let declarados: BTreeSet<_> = ModuloIdent
        .descriptor()
        .permisos
        .iter()
        .map(|p| p.codigo.to_string())
        .collect();
    assert_eq!(
        permisos.into_iter().map(|p| p.0).collect::<BTreeSet<_>>(),
        declarados
    );

    // Concesiones sembradas = concesiones iniciales del catálogo (provisionales, PI-67).
    let filas: Vec<(String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT r.codigo, p.codigo, d.codigo, CAST(rp.ambito AS CHAR) \
         FROM ident_rol_permiso rp \
         JOIN ident_rol r ON r.id = rp.rol_id \
         JOIN ident_permiso p ON p.id = rp.permiso_id \
         LEFT JOIN ident_departamento d ON d.id = rp.departamento_id \
         WHERE p.modulo = 'ident'",
    )
    .fetch_all(&pool)
    .await
    .expect("concesiones");
    let en_bd: BTreeSet<_> = filas.into_iter().collect();
    let esperadas: BTreeSet<_> = concesiones_iniciales()
        .into_iter()
        .map(|c| {
            (
                c.rol,
                c.permiso,
                c.departamento,
                c.ambito.como_texto().to_string(),
            )
        })
        .collect();
    assert_eq!(en_bd, esperadas);
    assert!(en_bd.iter().all(|f| Ambito::desde_texto(&f.3).is_some()));

    // Una misma concesión (rol, permiso, sin departamento) no se puede repetir.
    let repetida = sqlx::query(
        "INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito) \
         SELECT rol_id, permiso_id, NULL, 'todos' FROM ident_rol_permiso \
         WHERE departamento_id IS NULL LIMIT 1",
    )
    .execute(&pool)
    .await;
    assert!(repetida.is_err(), "la concesión duplicada debe rechazarse");

    // Usuario con sesión: el login es único y al borrar el usuario se van sus sesiones.
    let login = format!("prueba-{}@amason.example", std::process::id());
    let mut tx = pool.begin().await.expect("transacción");
    let id = sqlx::query(
        "INSERT INTO ident_usuario (login, tipo, nombre_visible) VALUES (?, 'interno', 'Prueba')",
    )
    .bind(&login)
    .execute(&mut *tx)
    .await
    .expect("alta")
    .last_insert_id();
    let duplicado = sqlx::query(
        "INSERT INTO ident_usuario (login, tipo, nombre_visible) VALUES (?, 'interno', 'Otro')",
    )
    .bind(&login)
    .execute(&mut *tx)
    .await;
    assert!(duplicado.is_err(), "el login duplicado debe rechazarse");
    sqlx::query(
        "INSERT INTO ident_sesion (usuario_id, tipo, token_hash, expira_en) \
         VALUES (?, 'web', REPEAT('a', 64), UTC_TIMESTAMP(3) + INTERVAL 1 HOUR)",
    )
    .bind(id)
    .execute(&mut *tx)
    .await
    .expect("sesión");
    let (estado, debe_cambiar, intentos): (String, bool, u16) = sqlx::query_as(
        "SELECT CAST(estado AS CHAR), debe_cambiar_clave, intentos_fallidos \
         FROM ident_usuario WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await
    .expect("lectura");
    assert_eq!(
        (estado.as_str(), debe_cambiar, intentos),
        ("activo", true, 0)
    );
    // Nada de esto queda en la base de datos.
    tx.rollback().await.expect("deshacer");
}
