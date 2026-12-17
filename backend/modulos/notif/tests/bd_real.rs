//! Tablas, datos iniciales e interfaz de `notif` contra una MariaDB real.
//!
//! Solo se ejecuta si existe la variable `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); los
//! usuarios y avisos de prueba se borran al empezar y al terminar.

use std::collections::BTreeSet;

use ident::permisos::{RolAsignado, Sujeto};
use notif::ModuloNotif;
use notif::avisos::FiltroMisAvisos;
use notif::catalogo::CONCESIONES;
use notif::interfaz::{self, Destino, NuevoAviso};
use notif::servicio::ServicioNotif;
use nucleo::ErrorNucleo;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::modulo::Modulo;
use nucleo::registro::RegistroModulos;
use sqlx::MySqlPool;

const PREFIJO: &str = "prueba-notif-bd-";

async fn preparar() -> Option<MySqlPool> {
    let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") else {
        eprintln!("AMASON_BD_URL_PRUEBAS no definida: prueba omitida");
        return None;
    };
    let pool = bd::crear_pool(&ConfigBd {
        url,
        max_conexiones: 2,
        segundos_espera: 5,
    })
    .expect("pool");
    let mut registro = RegistroModulos::new();
    registro.registrar(ident::ModuloIdent).expect("dependencia");
    registro.registrar(ModuloNotif).expect("registro");
    let activos = registro
        .resolver(&["ident".to_string(), notif::CODIGO.to_string()])
        .expect("resuelve");
    // Dos veces: las migraciones deben ser repetibles.
    bd::migrar(&pool, &activos).await.expect("migra");
    bd::migrar(&pool, &activos).await.expect("migra otra vez");
    Some(pool)
}

async fn limpiar(pool: &MySqlPool) {
    let interno = format!("{PREFIJO}%@amason.example");
    let externo = format!("{PREFIJO}%@externo.example");
    for (sql, patron) in [
        (
            "DELETE n FROM notif_notificacion n JOIN ident_usuario u ON u.id = n.usuario_id \
             WHERE u.login LIKE ?",
            interno.as_str(),
        ),
        (
            "DELETE FROM notif_notificacion WHERE destino_externo LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
             WHERE u.login LIKE ?",
            interno.as_str(),
        ),
        (
            "DELETE FROM ident_usuario WHERE login LIKE ?",
            interno.as_str(),
        ),
    ] {
        sqlx::query(sql)
            .bind(patron)
            .execute(pool)
            .await
            .expect("limpieza");
    }
}

/// Usuario de prueba con un rol en un departamento, creado directamente en la BD.
async fn usuario(pool: &MySqlPool, nombre: &str, rol: &str, departamento: Option<&str>) -> u64 {
    let login = format!("{PREFIJO}{nombre}@amason.example");
    let id = sqlx::query(
        "INSERT INTO ident_usuario (login, nombre_visible, tipo, clave_hash) \
         VALUES (?, ?, 'interno', 'sin-clave')",
    )
    .bind(&login)
    .bind(nombre)
    .execute(pool)
    .await
    .expect("usuario")
    .last_insert_id();
    sqlx::query(
        "INSERT INTO ident_usuario_rol (usuario_id, rol_id, departamento_id, desde) \
         SELECT ?, r.id, d.id, UTC_DATE() FROM ident_rol r \
         LEFT JOIN ident_departamento d ON d.codigo = ? WHERE r.codigo = ?",
    )
    .bind(id)
    .bind(departamento)
    .bind(rol)
    .execute(pool)
    .await
    .expect("rol");
    id
}

fn sujeto(id: u64, rol: &str, departamento: Option<&str>) -> Sujeto {
    Sujeto {
        usuario_id: id,
        activo: true,
        roles: vec![RolAsignado::new(rol, departamento)],
    }
}

/// Una sola prueba con dos partes: dos pruebas a la vez migrarían a la vez la misma BD.
#[tokio::test]
async fn notif_contra_bd_real() {
    let Some(pool) = preparar().await else {
        return;
    };
    migra_y_siembra_permisos_y_concesiones(&pool).await;
    otros_modulos_avisan_y_cada_usuario_gestiona_los_suyos(&pool).await;
}

async fn migra_y_siembra_permisos_y_concesiones(pool: &MySqlPool) {
    // Están todas las tablas del módulo.
    let tablas: Vec<(String,)> = sqlx::query_as(
        "SELECT CAST(table_name AS CHAR) FROM information_schema.tables \
         WHERE table_schema = DATABASE() AND table_name LIKE 'notif\\_%'",
    )
    .fetch_all(pool)
    .await
    .expect("tablas");
    assert_eq!(
        tablas.into_iter().map(|t| t.0).collect::<BTreeSet<_>>(),
        BTreeSet::from(["notif_correo".to_string(), "notif_notificacion".to_string()])
    );

    // Permisos sembrados = permisos que declara el módulo.
    let permisos: Vec<(String,)> =
        sqlx::query_as("SELECT codigo FROM ident_permiso WHERE modulo = 'notif'")
            .fetch_all(pool)
            .await
            .expect("permisos");
    let declarados: BTreeSet<_> = ModuloNotif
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
         WHERE p.modulo = 'notif'",
    )
    .fetch_all(pool)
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

async fn otros_modulos_avisan_y_cada_usuario_gestiona_los_suyos(pool: &MySqlPool) {
    let pool = pool.clone();
    limpiar(&pool).await;

    let repartidor = usuario(&pool, "repartidor", "REPARTIDOR", Some("LOG")).await;
    let ventas = usuario(&pool, "ventas", "VENTAS", Some("VENT")).await;
    let compras = usuario(&pool, "compras", "JEFE_DEPTO", Some("COMP")).await;
    let jefe = usuario(&pool, "jefe", "JEFE_DEPTO", Some("VENT")).await;

    // --- La interfaz guarda el aviso en la transacción del módulo que avisa.
    let mut tx = pool.begin().await.expect("tx");
    let normal = interfaz::avisar(
        &mut tx,
        &Destino::Usuario(repartidor),
        &NuevoAviso::new("envios.estado_cambiado", "Envío en reparto")
            .con_cuerpo("El envío E-1 sale hoy.")
            .sobre("envios_envio", 900_001),
    )
    .await
    .expect("aviso normal");
    let critico = interfaz::avisar(
        &mut tx,
        &Destino::Usuario(repartidor),
        &NuevoAviso::new("reparto.pedido_cancelado", "Pedido cancelado")
            .sobre("envios_envio", 900_001)
            .critico()
            .con_confirmacion()
            .por(ventas),
    )
    .await
    .expect("aviso crítico");
    tx.commit().await.expect("commit");

    // Si la operación del que avisa se deshace, el aviso también.
    let mut tx = pool.begin().await.expect("tx");
    interfaz::avisar(
        &mut tx,
        &Destino::Usuario(compras),
        &NuevoAviso::new("compras.prueba", "No debe quedar"),
    )
    .await
    .expect("aviso");
    tx.rollback().await.expect("rollback");

    // A quien no tiene cuenta, por correo (simulado, PI-86), y sin confirmación.
    let mut conexion = pool.acquire().await.expect("conexión");
    let externo = format!("{PREFIJO}cliente@externo.example");
    interfaz::avisar(
        &mut conexion,
        &Destino::Externo(externo.to_uppercase()),
        &NuevoAviso::new("envios.estado_cambiado", "Tu pedido está en camino"),
    )
    .await
    .expect("aviso externo");
    let r = interfaz::avisar(
        &mut conexion,
        &Destino::Externo(externo.clone()),
        &NuevoAviso::new("reparto.ruta_cambiada", "x").con_confirmacion(),
    )
    .await;
    assert!(matches!(r, Err(ErrorNucleo::Validacion { .. })));
    let r = interfaz::avisar(
        &mut conexion,
        &Destino::Usuario(u64::MAX),
        &NuevoAviso::new("envios.estado_cambiado", "x"),
    )
    .await;
    assert!(matches!(r, Err(ErrorNucleo::Validacion { .. })));
    let r = interfaz::avisar(
        &mut conexion,
        &Destino::Usuario(repartidor),
        &NuevoAviso::new("sin_modulo", "x"),
    )
    .await;
    assert!(matches!(r, Err(ErrorNucleo::Validacion { .. })));
    let (canal, enviada): (String, bool) = sqlx::query_as(
        "SELECT CAST(canal AS CHAR), enviada_en IS NOT NULL FROM notif_notificacion \
         WHERE destino_externo = ?",
    )
    .bind(&externo)
    .fetch_one(&pool)
    .await
    .expect("aviso externo guardado en minúsculas");
    assert_eq!((canal.as_str(), enviada), ("correo", true));

    // --- Avisos de grupo: a quien puede hacer algo con el dato (PI-100). Dar de alta usuarios en
    //     Ventas lo puede el jefe de Ventas (su dpto.), no el de Compras ni el resto.
    let ids = interfaz::avisar_a_quien_puede(
        &mut conexion,
        "ident.usuarios_crear",
        Some("VENT"),
        &NuevoAviso::new("terceros.aviso_de_prueba", "Aviso al departamento"),
    )
    .await
    .expect("aviso de grupo");
    let destinatarios: Vec<(u64,)> = sqlx::query_as(
        "SELECT usuario_id FROM notif_notificacion WHERE evento = 'terceros.aviso_de_prueba' \
         AND usuario_id IN (?, ?, ?, ?)",
    )
    .bind(repartidor)
    .bind(ventas)
    .bind(compras)
    .bind(jefe)
    .fetch_all(&pool)
    .await
    .expect("destinatarios");
    assert_eq!(destinatarios, vec![(jefe,)]);
    // Repetidos, una vez; nadie de más.
    let ids_lista = interfaz::avisar_a_usuarios(
        &mut conexion,
        &[compras, compras, ventas],
        &NuevoAviso::new("terceros.lista", "Aviso a una lista"),
    )
    .await
    .expect("aviso a una lista");
    assert_eq!(ids_lista.len(), 2);
    sqlx::query("DELETE FROM notif_notificacion WHERE id IN (?, ?)")
        .bind(ids_lista[0])
        .bind(ids_lista[1])
        .execute(&pool)
        .await
        .expect("limpia lista");
    for id in ids {
        sqlx::query("DELETE FROM notif_notificacion WHERE id = ?")
            .bind(id)
            .execute(&pool)
            .await
            .expect("limpia grupo");
    }

    // Los avisos de un registro, para saber si se ha confirmado (PI-107).
    let del_envio: Vec<u64> = interfaz::avisos_de(&mut conexion, "envios_envio", 900_001)
        .await
        .expect("avisos del envío")
        .into_iter()
        .filter(|a| a.usuario_id == Some(repartidor))
        .map(|a| a.id)
        .collect();
    assert_eq!(del_envio, vec![normal, critico]);
    drop(conexion);

    // --- El repartidor ve solo los suyos.
    let servicio = ServicioNotif::new(pool.clone());
    let actor = sujeto(repartidor, "REPARTIDOR", Some("LOG"));
    let pagina = servicio
        .mis_avisos(&actor, &FiltroMisAvisos::default())
        .await
        .expect("listado");
    assert_eq!(pagina.total, 2);
    assert_eq!(
        pagina.datos.iter().map(|a| a.id).collect::<Vec<_>>(),
        vec![critico, normal]
    );
    let resumen = servicio.mi_resumen(&actor).await.expect("resumen");
    assert_eq!(
        (
            resumen.no_leidos,
            resumen.criticos_no_leidos,
            resumen.sin_confirmar
        ),
        (2, 1, 1)
    );
    let criticos = servicio
        .mis_avisos(
            &actor,
            &FiltroMisAvisos {
                prioridad: Some(notif::dominio::Prioridad::Critica),
                ..FiltroMisAvisos::default()
            },
        )
        .await
        .expect("críticos");
    assert_eq!(criticos.total, 1);
    let de_envios = servicio
        .mis_avisos(
            &actor,
            &FiltroMisAvisos {
                evento: Some("envios."),
                ..FiltroMisAvisos::default()
            },
        )
        .await
        .expect("por evento");
    assert_eq!(de_envios.total, 1);

    // El de otro usuario no existe para él.
    let otro = sujeto(compras, "JEFE_DEPTO", Some("COMP"));
    assert!(matches!(
        servicio.mi_aviso(&otro, normal).await,
        Err(ErrorNucleo::NoEncontrado(_))
    ));
    assert!(matches!(
        servicio.marcar_leido(&otro, normal).await,
        Err(ErrorNucleo::NoEncontrado(_))
    ));

    // Sin el permiso, 403 (y el intento de cambio queda en la auditoría).
    let sin_roles = Sujeto {
        usuario_id: repartidor,
        activo: true,
        roles: vec![],
    };
    assert!(matches!(
        servicio
            .mis_avisos(&sin_roles, &FiltroMisAvisos::default())
            .await,
        Err(ErrorNucleo::Prohibido { .. })
    ));
    assert!(matches!(
        servicio.confirmar(&sin_roles, critico).await,
        Err(ErrorNucleo::Prohibido { .. })
    ));

    // «Leer todos» no da por leído lo que espera confirmación.
    assert_eq!(servicio.marcar_todos_leidos(&actor).await.expect("leer"), 1);
    let resumen = servicio.mi_resumen(&actor).await.expect("resumen");
    assert_eq!((resumen.no_leidos, resumen.sin_confirmar), (1, 1));
    assert!(matches!(
        servicio.confirmar(&actor, normal).await,
        Err(ErrorNucleo::Conflicto(_))
    ));
    let confirmado = servicio.confirmar(&actor, critico).await.expect("confirma");
    assert!(confirmado.confirmado_en.is_some() && confirmado.leido_en.is_some());
    let otra_vez = servicio
        .confirmar(&actor, critico)
        .await
        .expect("idempotente");
    assert_eq!(otra_vez.confirmado_en, confirmado.confirmado_en);
    let resumen = servicio.mi_resumen(&actor).await.expect("resumen");
    assert_eq!((resumen.no_leidos, resumen.sin_confirmar), (0, 0));
    let (apuntes,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE modulo = 'notif' \
         AND entidad = 'notif_notificacion' AND entidad_id = ? AND resultado = 'ok'",
    )
    .bind(critico.to_string())
    .fetch_one(&pool)
    .await
    .expect("auditoría");
    assert_eq!(apuntes, 1);

    // Validación de la paginación.
    assert!(matches!(
        servicio
            .mis_avisos(
                &actor,
                &FiltroMisAvisos {
                    pagina: 0,
                    ..FiltroMisAvisos::default()
                }
            )
            .await,
        Err(ErrorNucleo::Validacion { .. })
    ));

    limpiar(&pool).await;
}
