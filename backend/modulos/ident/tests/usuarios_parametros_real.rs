//! Modificación y eliminación de usuarios y parámetros del sistema contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Todos los datos son ficticios (RF-06) y
//! los usuarios de prueba se borran al empezar y al terminar. El parámetro que se cambia vuelve
//! a su valor inicial.

use chrono::Utc;
use ident::ModuloIdent;
use ident::gestion::{CambiosUsuario, NuevaAsignacion};
use ident::permisos::Sujeto;
use ident::servicio::{NuevoUsuario, Origen, ServicioIdent, TipoSesion, TipoUsuario};
use nucleo::ErrorNucleo;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::registro::RegistroModulos;
use sqlx::MySqlPool;

const CLAVE: &str = "clave-inicial-de-prueba";
const RETENCION: &str = "auditoria.retencion_dias";

async fn limpiar(pool: &MySqlPool) {
    for sql in [
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login LIKE 'prueba-%@amason.example'",
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.concedido_por \
         WHERE u.login LIKE 'prueba-%@amason.example'",
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-%@amason.example'",
    ] {
        sqlx::query(sql).execute(pool).await.expect("limpieza");
    }
}

fn prohibido<T>(r: &Result<T, ErrorNucleo>) -> bool {
    matches!(r, Err(ErrorNucleo::Prohibido { .. }))
}

fn conflicto<T>(r: &Result<T, ErrorNucleo>) -> bool {
    matches!(r, Err(ErrorNucleo::Conflicto(_)))
}

fn no_valido<T>(r: &Result<T, ErrorNucleo>, campo_esperado: &str) -> bool {
    matches!(r, Err(ErrorNucleo::Validacion { campo, .. }) if campo == campo_esperado)
}

async fn entrar(servicio: &ServicioIdent, login: &str) -> Sujeto {
    let ahora = Utc::now();
    let sesion = servicio
        .iniciar_sesion(
            login,
            CLAVE,
            Origen {
                tipo: TipoSesion::Web,
                ip: Some("192.0.2.30"),
                agente: Some("pruebas"),
            },
            ahora,
        )
        .await
        .expect("inicio de sesión");
    servicio
        .validar_sesion(&sesion.token, ahora)
        .await
        .expect("sesión")
        .sujeto
}

async fn fila(pool: &MySqlPool, id: u64) -> Option<(String, String)> {
    sqlx::query_as("SELECT login, nombre_visible FROM ident_usuario WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
        .expect("usuario")
}

/// Último apunte sobre una entidad: acción, resultado y valores de antes.
async fn ultimo_apunte(pool: &MySqlPool, entidad: &str) -> (String, String, Option<String>) {
    sqlx::query_as(
        "SELECT accion, resultado, valores_antes FROM nucleo_auditoria \
         WHERE entidad = ? ORDER BY id DESC LIMIT 1",
    )
    .bind(entidad)
    .fetch_one(pool)
    .await
    .expect("apunte")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn modificar_eliminar_y_parametros() {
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
    let mut registro = RegistroModulos::new();
    registro.registrar(ModuloIdent).expect("registro");
    let activos = registro
        .resolver(&[ident::CODIGO.to_string()])
        .expect("resuelve");
    bd::migrar(&pool, &activos).await.expect("migra");
    limpiar(&pool).await;

    let servicio = ServicioIdent::new(pool.clone());
    let ahora = Utc::now();

    // --- Preparación: superadministrador, administrador, jefe de ventas y empleados.
    let root_id = servicio
        .crear_primer_superadministrador("prueba-root@amason.example", "Prueba Raíz", CLAVE)
        .await
        .expect("primer superadministrador");
    let root = entrar(&servicio, "prueba-root@amason.example").await;
    let alta = |login: &'static str, rol: &'static str, departamento: &'static str| NuevoUsuario {
        login,
        nombre_visible: "Prueba",
        tipo: TipoUsuario::Interno,
        rol,
        departamento: Some(departamento),
        clave_inicial: CLAVE,
    };
    let admin_id = servicio
        .crear_usuario(&root, &alta("prueba-admin@amason.example", "ADMIN", "ADM"))
        .await
        .expect("administrador");
    servicio
        .crear_usuario(
            &root,
            &alta("prueba-jefe@amason.example", "JEFE_DEPTO", "VENT"),
        )
        .await
        .expect("jefe");
    let admin = entrar(&servicio, "prueba-admin@amason.example").await;
    let jefe = entrar(&servicio, "prueba-jefe@amason.example").await;
    let vendedor_id = servicio
        .crear_usuario(
            &jefe,
            &alta("prueba-vende@amason.example", "VENTAS", "VENT"),
        )
        .await
        .expect("vendedor");
    let comprador_id = servicio
        .crear_usuario(
            &admin,
            &alta("prueba-compra@amason.example", "COMPRAS", "COMP"),
        )
        .await
        .expect("comprador");
    let vendedor = entrar(&servicio, "prueba-vende@amason.example").await;

    // --- Modificar: el jefe, solo a los de su departamento; el empleado, a nadie.
    let nombre = |n: &'static str| CambiosUsuario {
        nombre_visible: Some(n),
        ..CambiosUsuario::default()
    };
    servicio
        .modificar_usuario(&jefe, vendedor_id, &nombre("  Vendedora Renombrada "))
        .await
        .expect("el jefe modifica a los suyos");
    assert_eq!(
        fila(&pool, vendedor_id).await,
        Some((
            "prueba-vende@amason.example".into(),
            "Vendedora Renombrada".into()
        ))
    );
    let (accion, resultado, antes) = ultimo_apunte(&pool, "ident_usuario").await;
    assert_eq!(
        (accion.as_str(), resultado.as_str()),
        ("modificacion", "ok")
    );
    assert!(antes.is_some_and(|a| a.contains("\"Prueba\"")));
    let r = servicio
        .modificar_usuario(&jefe, comprador_id, &nombre("Otro"))
        .await;
    assert!(prohibido(&r), "{r:?}");
    let (accion, resultado, _) = ultimo_apunte(&pool, "ident_usuario").await;
    assert_eq!(
        (accion.as_str(), resultado.as_str()),
        ("modificacion", "denegado")
    );
    let r = servicio
        .modificar_usuario(&vendedor, vendedor_id, &nombre("Yo"))
        .await;
    assert!(prohibido(&r), "{r:?}");
    // P-07: al superadministrador solo lo modifica otro superadministrador.
    let r = servicio
        .modificar_usuario(&admin, root_id, &nombre("Otro"))
        .await;
    assert!(prohibido(&r), "{r:?}");

    // --- Modificar: correo normalizado, único y con forma de correo.
    let correo = |c: &'static str| CambiosUsuario {
        login: Some(c),
        ..CambiosUsuario::default()
    };
    servicio
        .modificar_usuario(
            &admin,
            comprador_id,
            &correo(" Prueba-Compras@amason.example "),
        )
        .await
        .expect("cambio de correo");
    assert_eq!(
        fila(&pool, comprador_id).await.map(|f| f.0).as_deref(),
        Some("prueba-compras@amason.example")
    );
    let r = servicio
        .modificar_usuario(&admin, comprador_id, &correo("prueba-vende@amason.example"))
        .await;
    assert!(conflicto(&r), "{r:?}");
    let r = servicio
        .modificar_usuario(&admin, comprador_id, &correo("sin-arroba"))
        .await;
    assert!(no_valido(&r, "login"), "{r:?}");
    let r = servicio
        .modificar_usuario(&admin, comprador_id, &nombre("   "))
        .await;
    assert!(no_valido(&r, "nombre_visible"), "{r:?}");
    let r = servicio
        .modificar_usuario(&admin, comprador_id, &CambiosUsuario::default())
        .await;
    assert!(no_valido(&r, "nombre_visible"), "{r:?}");
    let r = servicio
        .modificar_usuario(&admin, u64::MAX, &nombre("Nadie"))
        .await;
    assert!(matches!(r, Err(ErrorNucleo::NoEncontrado(_))), "{r:?}");

    // --- Eliminar: solo administración, y solo a quien ya está de baja (P-08, PI-98).
    let r = servicio.eliminar_usuario(&jefe, vendedor_id).await;
    assert!(prohibido(&r), "{r:?}");
    let r = servicio.eliminar_usuario(&admin, vendedor_id).await;
    assert!(conflicto(&r), "{r:?}");
    assert!(fila(&pool, vendedor_id).await.is_some());
    servicio
        .dar_de_baja_usuario(&admin, vendedor_id, ahora)
        .await
        .expect("baja");
    servicio
        .eliminar_usuario(&admin, vendedor_id)
        .await
        .expect("eliminación");
    assert!(fila(&pool, vendedor_id).await.is_none());
    let (roles,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM ident_usuario_rol WHERE usuario_id = ?")
            .bind(vendedor_id)
            .fetch_one(&pool)
            .await
            .expect("roles");
    assert_eq!(roles, 0);
    let (accion, resultado, antes) = ultimo_apunte(&pool, "ident_usuario").await;
    assert_eq!((accion.as_str(), resultado.as_str()), ("eliminacion", "ok"));
    let antes = antes.expect("valores de antes");
    assert!(antes.contains("prueba-vende@amason.example") && antes.contains("VENTAS"));
    assert!(!antes.contains("clave"));
    let r = servicio.eliminar_usuario(&admin, vendedor_id).await;
    assert!(matches!(r, Err(ErrorNucleo::NoEncontrado(_))), "{r:?}");

    // --- Eliminar: quien figura en otros registros se queda de baja (RNF-08).
    servicio
        .asignar_rol(
            &admin,
            comprador_id,
            &NuevaAsignacion {
                rol: "VENTAS",
                departamento: Some("VENT"),
                hasta: None,
            },
            ahora,
        )
        .await
        .expect("el administrador concede un rol");
    servicio
        .dar_de_baja_usuario(&root, admin_id, ahora)
        .await
        .expect("baja del administrador");
    let r = servicio.eliminar_usuario(&root, admin_id).await;
    assert!(conflicto(&r), "{r:?}");
    assert!(fila(&pool, admin_id).await.is_some());

    // --- Parámetros: solo el superadministrador los ve y los cambia.
    let r = servicio.listar_parametros(&jefe).await;
    assert!(prohibido(&r), "{r:?}");
    let parametros = servicio.listar_parametros(&root).await.expect("parámetros");
    let retencion = parametros
        .iter()
        .find(|p| p.clave == RETENCION)
        .expect("parámetro sembrado");
    assert_eq!(retencion.tipo, "entero");
    let inicial = retencion.valor.clone();
    assert!(parametros.windows(2).all(|p| p[0].clave < p[1].clave));

    let r = servicio.cambiar_parametro(&jefe, RETENCION, "30").await;
    assert!(prohibido(&r), "{r:?}");
    let (accion, resultado, _) = ultimo_apunte(&pool, "nucleo_parametro").await;
    assert_eq!(
        (accion.as_str(), resultado.as_str()),
        ("modificacion", "denegado")
    );
    let r = servicio.cambiar_parametro(&root, RETENCION, "un año").await;
    assert!(no_valido(&r, "valor"), "{r:?}");
    let r = servicio.cambiar_parametro(&root, "no.existe", "1").await;
    assert!(matches!(r, Err(ErrorNucleo::NoEncontrado(_))), "{r:?}");
    let cambiado = servicio
        .cambiar_parametro(&root, RETENCION, " 0400 ")
        .await
        .expect("cambio");
    assert_eq!(cambiado.valor, "400");
    assert!(cambiado.actualizado_en.is_some());
    let (accion, resultado, antes) = ultimo_apunte(&pool, "nucleo_parametro").await;
    assert_eq!(
        (accion.as_str(), resultado.as_str()),
        ("modificacion", "ok")
    );
    assert!(antes.is_some_and(|a| a.contains(&inicial)));
    let restaurado = servicio
        .cambiar_parametro(&root, RETENCION, &inicial)
        .await
        .expect("vuelta al valor inicial");
    assert_eq!(restaurado.valor, inicial);

    limpiar(&pool).await;
}
