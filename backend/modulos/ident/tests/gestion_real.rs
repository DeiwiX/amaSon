//! Gestión de usuarios y roles contra una MariaDB real: listado, bajas y asignación de roles.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Todos los datos son ficticios (RF-06) y
//! los usuarios de prueba se borran al empezar y al terminar.

use chrono::{Duration, Utc};
use ident::ModuloIdent;
use ident::gestion::{EstadoUsuario, FiltroUsuarios, NuevaAsignacion};
use ident::permisos::Sujeto;
use ident::servicio::{NuevoUsuario, Origen, ServicioIdent, TipoSesion, TipoUsuario};
use nucleo::ErrorNucleo;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::registro::RegistroModulos;
use sqlx::MySqlPool;

const CLAVE: &str = "clave-inicial-de-prueba";

async fn limpiar(pool: &MySqlPool) {
    for sql in [
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login LIKE 'prueba-%@amason.example'",
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-%@amason.example'",
    ] {
        sqlx::query(sql).execute(pool).await.expect("limpieza");
    }
}

fn web() -> Origen<'static> {
    Origen {
        tipo: TipoSesion::Web,
        ip: Some("192.0.2.20"),
        agente: Some("pruebas"),
    }
}

fn prohibido<T: std::fmt::Debug>(r: &Result<T, ErrorNucleo>) -> bool {
    matches!(r, Err(ErrorNucleo::Prohibido { .. }))
}

fn conflicto<T: std::fmt::Debug>(r: &Result<T, ErrorNucleo>) -> bool {
    matches!(r, Err(ErrorNucleo::Conflicto(_)))
}

/// Inicia sesión y devuelve el token y el sujeto con sus roles de ese momento.
async fn entrar(servicio: &ServicioIdent, login: &str) -> (String, Sujeto) {
    let ahora = Utc::now();
    let sesion = servicio
        .iniciar_sesion(login, CLAVE, web(), ahora)
        .await
        .expect("inicio de sesión");
    let sujeto = servicio
        .validar_sesion(&sesion.token, ahora)
        .await
        .expect("sesión")
        .sujeto;
    (sesion.token, sujeto)
}

fn buscar(texto: &str) -> FiltroUsuarios<'_> {
    FiltroUsuarios {
        buscar: Some(texto),
        ..FiltroUsuarios::default()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn listado_bajas_y_roles() {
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
    let hoy = ahora.date_naive();

    // --- Preparación: superadministrador, administrador, jefe de ventas y tres empleados.
    let root_id = servicio
        .crear_primer_superadministrador("prueba-root@amason.example", "Prueba Raíz", CLAVE)
        .await
        .expect("primer superadministrador");
    let (_, root) = entrar(&servicio, "prueba-root@amason.example").await;
    let alta = |login: &'static str,
                nombre: &'static str,
                tipo: TipoUsuario,
                rol: &'static str,
                departamento: Option<&'static str>| NuevoUsuario {
        login,
        nombre_visible: nombre,
        tipo,
        rol,
        departamento,
        clave_inicial: CLAVE,
    };
    let interno = TipoUsuario::Interno;
    let admin_id = servicio
        .crear_usuario(
            &root,
            &alta(
                "prueba-admin@amason.example",
                "Prueba Admin",
                interno,
                "ADMIN",
                Some("ADM"),
            ),
        )
        .await
        .expect("administrador");
    let jefe_id = servicio
        .crear_usuario(
            &root,
            &alta(
                "prueba-jefe@amason.example",
                "Prueba Jefe",
                interno,
                "JEFE_DEPTO",
                Some("VENT"),
            ),
        )
        .await
        .expect("jefe");
    let (_, admin) = entrar(&servicio, "prueba-admin@amason.example").await;
    let (token_jefe, jefe) = entrar(&servicio, "prueba-jefe@amason.example").await;
    let vendedor_id = servicio
        .crear_usuario(
            &jefe,
            &alta(
                "prueba-vendedor@amason.example",
                "Prueba Vendedor",
                interno,
                "VENTAS",
                Some("VENT"),
            ),
        )
        .await
        .expect("vendedor");
    let comprador_id = servicio
        .crear_usuario(
            &admin,
            &alta(
                "prueba-comprador@amason.example",
                "Prueba Comprador",
                interno,
                "COMPRAS",
                Some("COMP"),
            ),
        )
        .await
        .expect("comprador");
    // P-12: sin departamento (un cliente) solo da altas quien tiene el permiso para todos.
    let cliente_por_jefe = servicio
        .crear_usuario(
            &jefe,
            &alta(
                "prueba-cliente@amason.example",
                "Prueba Cliente",
                TipoUsuario::Cliente,
                "CLIENTE",
                None,
            ),
        )
        .await;
    assert!(prohibido(&cliente_por_jefe));
    servicio
        .crear_usuario(
            &admin,
            &alta(
                "prueba-cliente@amason.example",
                "Prueba Cliente",
                TipoUsuario::Cliente,
                "CLIENTE",
                None,
            ),
        )
        .await
        .expect("cliente");
    let (token_vendedor, vendedor) = entrar(&servicio, "prueba-vendedor@amason.example").await;

    // --- Listado: administración ve a todos; el jefe, solo a los de su departamento (P-02).
    let todos = servicio
        .listar_usuarios(&admin, &buscar("prueba-"))
        .await
        .expect("listado de administración");
    assert_eq!(todos.total, 6);
    assert_eq!(todos.datos.len(), 6);
    let nombres: Vec<&str> = todos
        .datos
        .iter()
        .map(|u| u.nombre_visible.as_str())
        .collect();
    let mut ordenados = nombres.clone();
    ordenados.sort_unstable();
    assert_eq!(nombres, ordenados, "el listado va ordenado por nombre");
    let del_admin = todos
        .datos
        .iter()
        .find(|u| u.id == admin_id)
        .expect("aparece el administrador");
    assert_eq!(del_admin.login, "prueba-admin@amason.example");
    assert_eq!(del_admin.estado, "activo");
    assert!(del_admin.ultimo_acceso.is_some());
    assert_eq!(del_admin.roles.len(), 1);
    assert_eq!(del_admin.roles[0].rol, "ADMIN");
    assert_eq!(del_admin.roles[0].departamento.as_deref(), Some("ADM"));
    assert_eq!(del_admin.roles[0].desde, hoy);
    assert_eq!(del_admin.roles[0].hasta, None);

    let del_jefe = servicio
        .listar_usuarios(&jefe, &buscar("prueba-"))
        .await
        .expect("listado del jefe");
    let ids: Vec<u64> = del_jefe.datos.iter().map(|u| u.id).collect();
    assert_eq!(del_jefe.total, 2);
    assert!(ids.contains(&jefe_id) && ids.contains(&vendedor_id));
    let ajeno = servicio
        .listar_usuarios(
            &jefe,
            &FiltroUsuarios {
                departamento: Some("COMP"),
                ..FiltroUsuarios::default()
            },
        )
        .await;
    assert!(prohibido(&ajeno));
    assert!(prohibido(
        &servicio
            .listar_usuarios(&vendedor, &FiltroUsuarios::default())
            .await
    ));

    // Filtros y paginación.
    let de_compras = servicio
        .listar_usuarios(
            &admin,
            &FiltroUsuarios {
                departamento: Some("COMP"),
                ..buscar("prueba-")
            },
        )
        .await
        .expect("filtro por departamento");
    assert_eq!(de_compras.total, 1);
    assert_eq!(de_compras.datos[0].id, comprador_id);
    let pagina_2 = servicio
        .listar_usuarios(
            &admin,
            &FiltroUsuarios {
                pagina: 2,
                tam: 4,
                ..buscar("prueba-")
            },
        )
        .await
        .expect("segunda página");
    assert_eq!((pagina_2.total, pagina_2.datos.len()), (6, 2));
    // Los comodines que escribe el usuario se buscan como texto, no como patrón.
    let comodin = servicio
        .listar_usuarios(&admin, &buscar("prueba%vendedor"))
        .await
        .expect("búsqueda literal");
    assert_eq!(comodin.total, 0);
    for malo in [
        FiltroUsuarios {
            tam: 0,
            ..FiltroUsuarios::default()
        },
        FiltroUsuarios {
            tam: 201,
            ..FiltroUsuarios::default()
        },
        FiltroUsuarios {
            pagina: 0,
            ..FiltroUsuarios::default()
        },
    ] {
        let r = servicio.listar_usuarios(&admin, &malo).await;
        assert!(matches!(r, Err(ErrorNucleo::Validacion { .. })));
    }

    // --- Roles (P-10, P-12, P-19): el jefe asigna roles de empleado en su departamento.
    let en_una_semana = hoy + Duration::days(7);
    let asignar = |rol: &'static str, departamento: Option<&'static str>| NuevaAsignacion {
        rol,
        departamento,
        hasta: None,
    };
    let temporal_id = servicio
        .asignar_rol(
            &jefe,
            vendedor_id,
            &NuevaAsignacion {
                hasta: Some(en_una_semana),
                ..asignar("ADMINISTRATIVO", Some("VENT"))
            },
            ahora,
        )
        .await
        .expect("rol temporal");
    let repetido = servicio
        .asignar_rol(&jefe, vendedor_id, &asignar("VENTAS", Some("VENT")), ahora)
        .await;
    assert!(conflicto(&repetido));
    let caducado = servicio
        .asignar_rol(
            &jefe,
            vendedor_id,
            &NuevaAsignacion {
                hasta: Some(hoy - Duration::days(1)),
                ..asignar("ALMACEN", Some("VENT"))
            },
            ahora,
        )
        .await;
    assert!(matches!(caducado, Err(ErrorNucleo::Validacion { .. })));
    for (rol, departamento) in [
        ("COMPRAS", Some("COMP")),    // otro departamento
        ("JEFE_DEPTO", Some("VENT")), // rol privilegiado
        ("CLIENTE", None),            // sin departamento
    ] {
        let r = servicio
            .asignar_rol(&jefe, vendedor_id, &asignar(rol, departamento), ahora)
            .await;
        assert!(prohibido(&r), "{rol}");
    }
    let inexistente = servicio
        .asignar_rol(
            &admin,
            vendedor_id,
            &asignar("NO_EXISTE", Some("VENT")),
            ahora,
        )
        .await;
    assert!(matches!(inexistente, Err(ErrorNucleo::Validacion { .. })));
    let a_nadie = servicio
        .asignar_rol(&admin, u64::MAX, &asignar("VENTAS", Some("VENT")), ahora)
        .await;
    assert!(matches!(a_nadie, Err(ErrorNucleo::NoEncontrado(_))));

    // El rol nuevo vale en el acto, sin cerrar la sesión (P-21), y aparece en el listado.
    let roles_vendedor = servicio
        .validar_sesion(&token_vendedor, ahora)
        .await
        .expect("sesión del vendedor")
        .sujeto
        .roles;
    assert_eq!(roles_vendedor.len(), 2);
    let ficha = servicio
        .listar_usuarios(&admin, &buscar("prueba-vendedor"))
        .await
        .expect("ficha");
    let temporal = ficha.datos[0]
        .roles
        .iter()
        .find(|r| r.id == temporal_id)
        .expect("rol temporal en el listado");
    assert_eq!(temporal.hasta, Some(en_una_semana));

    // P-03: solo el superadministrador da a un jefe un rol en otro departamento.
    let por_admin = servicio
        .asignar_rol(&admin, jefe_id, &asignar("COMPRAS", Some("COMP")), ahora)
        .await;
    assert!(prohibido(&por_admin));
    let excepcion_id = servicio
        .asignar_rol(&root, jefe_id, &asignar("COMPRAS", Some("COMP")), ahora)
        .await
        .expect("excepción concedida por el superadministrador");
    let jefe_ampliado = servicio
        .validar_sesion(&token_jefe, ahora)
        .await
        .expect("sesión del jefe")
        .sujeto;
    assert_eq!(jefe_ampliado.roles.len(), 2);
    // P-07: el rol de superadministrador y sus titulares no los toca el administrador.
    let ascenso = servicio
        .asignar_rol(&admin, vendedor_id, &asignar("SUPERADMIN", None), ahora)
        .await;
    assert!(prohibido(&ascenso));
    let sobre_root = servicio
        .asignar_rol(&admin, root_id, &asignar("VENTAS", Some("VENT")), ahora)
        .await;
    assert!(prohibido(&sobre_root));

    // --- Retirar roles: efecto inmediato y nunca sin superadministrador.
    servicio
        .retirar_rol(&jefe, vendedor_id, temporal_id, ahora)
        .await
        .expect("el jefe retira el rol que asignó");
    let otra_vez = servicio
        .retirar_rol(&jefe, vendedor_id, temporal_id, ahora)
        .await;
    assert!(matches!(otra_vez, Err(ErrorNucleo::NoEncontrado(_))));
    // Una asignación de días anteriores se cierra con fecha de ayer y deja de contar.
    sqlx::query("UPDATE ident_usuario_rol SET desde = UTC_DATE() - INTERVAL 3 DAY WHERE id = ?")
        .bind(excepcion_id)
        .execute(&pool)
        .await
        .expect("retrasa el inicio");
    let de_otro_usuario = servicio
        .retirar_rol(&root, vendedor_id, excepcion_id, ahora)
        .await;
    assert!(matches!(de_otro_usuario, Err(ErrorNucleo::NoEncontrado(_))));
    assert!(prohibido(
        &servicio
            .retirar_rol(&jefe, jefe_id, excepcion_id, ahora)
            .await
    ));
    servicio
        .retirar_rol(&root, jefe_id, excepcion_id, ahora)
        .await
        .expect("retirada");
    let (cerradas,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM ident_usuario_rol \
         WHERE id = ? AND hasta = UTC_DATE() - INTERVAL 1 DAY",
    )
    .bind(excepcion_id)
    .fetch_one(&pool)
    .await
    .expect("consulta");
    assert_eq!(cerradas, 1);
    let jefe_de_nuevo = servicio
        .validar_sesion(&token_jefe, ahora)
        .await
        .expect("sesión del jefe")
        .sujeto;
    assert_eq!(jefe_de_nuevo.roles.len(), 1);

    let rol_de_root = servicio
        .listar_usuarios(&root, &buscar("prueba-root"))
        .await
        .expect("ficha del superadministrador")
        .datos[0]
        .roles[0]
        .id;
    assert!(prohibido(
        &servicio
            .retirar_rol(&admin, root_id, rol_de_root, ahora)
            .await
    ));
    assert!(conflicto(
        &servicio
            .retirar_rol(&root, root_id, rol_de_root, ahora)
            .await
    ));

    // --- Bajas (P-13, P-21): solo administración; cierran las sesiones en el acto.
    assert!(prohibido(
        &servicio
            .dar_de_baja_usuario(&jefe, vendedor_id, ahora)
            .await
    ));
    assert!(prohibido(
        &servicio.dar_de_baja_usuario(&admin, root_id, ahora).await
    ));
    assert!(conflicto(
        &servicio.dar_de_baja_usuario(&admin, admin_id, ahora).await
    ));
    assert!(conflicto(
        &servicio.dar_de_baja_usuario(&root, root_id, ahora).await
    ));
    servicio
        .dar_de_baja_usuario(&admin, vendedor_id, ahora)
        .await
        .expect("baja");
    assert!(matches!(
        servicio.validar_sesion(&token_vendedor, ahora).await,
        Err(ErrorNucleo::NoAutenticado)
    ));
    assert!(matches!(
        servicio
            .iniciar_sesion("prueba-vendedor@amason.example", CLAVE, web(), ahora)
            .await,
        Err(ErrorNucleo::NoAutenticado)
    ));
    assert!(conflicto(
        &servicio
            .dar_de_baja_usuario(&admin, vendedor_id, ahora)
            .await
    ));
    let de_baja = servicio
        .listar_usuarios(
            &admin,
            &FiltroUsuarios {
                estado: Some(EstadoUsuario::Baja),
                ..buscar("prueba-")
            },
        )
        .await
        .expect("filtro por estado");
    assert_eq!(de_baja.total, 1);
    assert_eq!(de_baja.datos[0].id, vendedor_id);
    // Un usuario de baja ya no puede nada, aunque conserve el sujeto de antes.
    let mut vendedor_de_baja = vendedor.clone();
    vendedor_de_baja.activo = false;
    assert!(prohibido(
        &servicio
            .listar_usuarios(&vendedor_de_baja, &FiltroUsuarios::default())
            .await
    ));

    // Reactivar (PI-98): conserva roles y contraseña.
    assert!(prohibido(
        &servicio.reactivar_usuario(&jefe, vendedor_id).await
    ));
    assert!(conflicto(
        &servicio.reactivar_usuario(&admin, comprador_id).await
    ));
    servicio
        .reactivar_usuario(&admin, vendedor_id)
        .await
        .expect("reactivación");
    let (_, reactivado) = entrar(&servicio, "prueba-vendedor@amason.example").await;
    assert_eq!(reactivado.roles.len(), 1);

    // --- Auditoría (RF-106): queda lo hecho y lo denegado.
    let apuntes = |resultado: &'static str, entidad: &'static str| {
        let pool = pool.clone();
        async move {
            let (n,): (i64,) = sqlx::query_as(
                "SELECT COUNT(*) FROM nucleo_auditoria \
                 WHERE modulo = 'ident' AND entidad = ? AND resultado = ? AND usuario_id IN (?, ?, ?)",
            )
            .bind(entidad)
            .bind(resultado)
            .bind(root_id)
            .bind(admin_id)
            .bind(jefe_id)
            .fetch_one(&pool)
            .await
            .expect("auditoría");
            n
        }
    };
    assert!(apuntes("ok", "ident_usuario_rol").await >= 4);
    assert!(apuntes("denegado", "ident_usuario_rol").await >= 6);
    assert!(apuntes("denegado", "ident_usuario").await >= 3);

    limpiar(&pool).await;
}
