//! Consulta de la auditoría contra una MariaDB real: administración ve todo y cada jefe, lo de
//! su departamento (P-11).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Todos los datos son ficticios (RF-06) y
//! los usuarios de prueba se borran al empezar y al terminar. Los apuntes no se borran: la
//! auditoría solo admite inserciones.

use chrono::Utc;
use ident::ModuloIdent;
use ident::auditoria::FiltroConsulta;
use ident::gestion::NuevaAsignacion;
use ident::permisos::Sujeto;
use ident::servicio::{NuevoUsuario, Origen, ServicioIdent, TipoSesion, TipoUsuario};
use nucleo::ErrorNucleo;
use nucleo::auditoria::{Accion, ResultadoAccion};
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

fn prohibido<T: std::fmt::Debug>(r: &Result<T, ErrorNucleo>) -> bool {
    matches!(r, Err(ErrorNucleo::Prohibido { .. }))
}

fn no_valido<T: std::fmt::Debug>(r: &Result<T, ErrorNucleo>, campo: &str) -> bool {
    matches!(r, Err(ErrorNucleo::Validacion { campo: c, .. }) if c == campo)
}

async fn entrar(servicio: &ServicioIdent, login: &str) -> Sujeto {
    let ahora = Utc::now();
    let origen = Origen {
        tipo: TipoSesion::Web,
        ip: Some("192.0.2.40"),
        agente: Some("pruebas"),
    };
    let sesion = servicio
        .iniciar_sesion(login, CLAVE, origen, ahora)
        .await
        .expect("inicio de sesión");
    servicio
        .validar_sesion(&sesion.token, ahora)
        .await
        .expect("sesión")
        .sujeto
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn administracion_ve_todo_y_cada_jefe_lo_suyo() {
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
    // Solo se miran los apuntes de esta ejecución (otras pruebas escriben justo antes).
    let inicio = Utc::now();
    let desde_inicio = || FiltroConsulta {
        desde: Some(inicio),
        tam: 200,
        ..FiltroConsulta::default()
    };

    // --- Preparación: dos departamentos con su jefe y un empleado cada uno.
    let root_id = servicio
        .crear_primer_superadministrador("prueba-root@amason.example", "Prueba Raíz", CLAVE)
        .await
        .expect("primer superadministrador");
    let root = entrar(&servicio, "prueba-root@amason.example").await;
    let alta = |login: &'static str,
                nombre: &'static str,
                rol: &'static str,
                departamento: &'static str| NuevoUsuario {
        login,
        nombre_visible: nombre,
        tipo: TipoUsuario::Interno,
        rol,
        departamento: Some(departamento),
        clave_inicial: CLAVE,
    };
    let admin_id = servicio
        .crear_usuario(
            &root,
            &alta(
                "prueba-admin@amason.example",
                "Prueba Admin",
                "ADMIN",
                "ADM",
            ),
        )
        .await
        .expect("administrador");
    let jefe_ventas_id = servicio
        .crear_usuario(
            &root,
            &alta(
                "prueba-jefe@amason.example",
                "Prueba Jefe Ventas",
                "JEFE_DEPTO",
                "VENT",
            ),
        )
        .await
        .expect("jefe de ventas");
    servicio
        .crear_usuario(
            &root,
            &alta(
                "prueba-jefa@amason.example",
                "Prueba Jefa Compras",
                "JEFE_DEPTO",
                "COMP",
            ),
        )
        .await
        .expect("jefa de compras");
    let admin = entrar(&servicio, "prueba-admin@amason.example").await;
    let jefe_ventas = entrar(&servicio, "prueba-jefe@amason.example").await;
    let jefa_compras = entrar(&servicio, "prueba-jefa@amason.example").await;
    let vendedor_id = servicio
        .crear_usuario(
            &jefe_ventas,
            &alta(
                "prueba-vendedor@amason.example",
                "Prueba Vendedor",
                "VENTAS",
                "VENT",
            ),
        )
        .await
        .expect("vendedor");
    let comprador_id = servicio
        .crear_usuario(
            &jefa_compras,
            &alta(
                "prueba-comprador@amason.example",
                "Prueba Comprador",
                "COMPRAS",
                "COMP",
            ),
        )
        .await
        .expect("comprador");
    let vendedor = entrar(&servicio, "prueba-vendedor@amason.example").await;
    // El administrador da al vendedor un segundo rol en ventas.
    servicio
        .asignar_rol(
            &admin,
            vendedor_id,
            &NuevaAsignacion {
                rol: "ADMINISTRATIVO",
                departamento: Some("VENT"),
                hasta: None,
            },
            Utc::now(),
        )
        .await
        .expect("asignación");

    // --- Sin el permiso no se consulta, y el intento queda apuntado.
    assert!(prohibido(
        &servicio
            .consultar_auditoria(&vendedor, &desde_inicio())
            .await
    ));

    // --- Administración ve toda la auditoría (P-11).
    let todo = servicio
        .consultar_auditoria(&admin, &desde_inicio())
        .await
        .expect("auditoría completa");
    assert_eq!(todo.total as usize, todo.datos.len());
    assert!(
        todo.datos
            .windows(2)
            .all(|par| par[0].momento >= par[1].momento),
        "del más reciente al más antiguo"
    );
    let altas = servicio
        .consultar_auditoria(
            &admin,
            &FiltroConsulta {
                accion: Some(Accion::Alta),
                entidad: Some("ident_usuario"),
                ..desde_inicio()
            },
        )
        .await
        .expect("altas");
    // El superadministrador inicial y los cinco usuarios.
    assert_eq!(altas.total, 6);
    let alta_vendedor = altas
        .datos
        .iter()
        .find(|a| a.entidad_id.as_deref() == Some(vendedor_id.to_string().as_str()))
        .expect("alta del vendedor");
    assert_eq!(alta_vendedor.departamento.as_deref(), Some("VENT"));
    let autor = alta_vendedor.autor.as_ref().expect("autor");
    assert_eq!(autor.id, jefe_ventas_id);
    assert_eq!(autor.login.as_deref(), Some("prueba-jefe@amason.example"));
    assert_eq!(autor.nombre_visible.as_deref(), Some("Prueba Jefe Ventas"));
    let despues = alta_vendedor.valores_despues.as_ref().expect("valores");
    assert_eq!(despues["login"], "prueba-vendedor@amason.example");
    assert_eq!(alta_vendedor.resultado, "ok");
    // El alta de instalación no tiene autor ni departamento.
    let alta_root = altas
        .datos
        .iter()
        .find(|a| a.entidad_id.as_deref() == Some(root_id.to_string().as_str()))
        .expect("alta del superadministrador");
    assert!(alta_root.autor.is_none() && alta_root.departamento.is_none());
    // En ningún apunte hay contraseñas ni sus hashes.
    let volcado = format!("{:?}", todo.datos);
    assert!(!volcado.contains("argon2") && !volcado.contains(CLAVE));

    // Filtros: por departamento, por autor y por resultado.
    let de_compras = servicio
        .consultar_auditoria(
            &admin,
            &FiltroConsulta {
                departamento: Some("COMP"),
                ..desde_inicio()
            },
        )
        .await
        .expect("apuntes de compras");
    assert_eq!(de_compras.total, 2);
    assert!(
        de_compras
            .datos
            .iter()
            .any(|a| a.entidad_id.as_deref() == Some(comprador_id.to_string().as_str()))
    );
    let denegados = servicio
        .consultar_auditoria(
            &admin,
            &FiltroConsulta {
                resultado: Some(ResultadoAccion::Denegado),
                entidad: Some("nucleo_auditoria"),
                ..desde_inicio()
            },
        )
        .await
        .expect("denegados");
    assert_eq!(denegados.total, 1);
    assert_eq!(
        denegados.datos[0].autor.as_ref().map(|a| a.id),
        Some(vendedor_id)
    );
    assert_eq!(denegados.datos[0].accion, "consulta");

    // Paginación. Cada consulta añade su propio apunte, así que para que las páginas no se
    // desplacen se fija el final del intervalo, como hará el frontend.
    let corte = Some(Utc::now());
    let primera = servicio
        .consultar_auditoria(
            &admin,
            &FiltroConsulta {
                tam: 2,
                hasta: corte,
                ..desde_inicio()
            },
        )
        .await
        .expect("primera página");
    let segunda = servicio
        .consultar_auditoria(
            &admin,
            &FiltroConsulta {
                tam: 2,
                pagina: 2,
                hasta: corte,
                ..desde_inicio()
            },
        )
        .await
        .expect("segunda página");
    assert_eq!(primera.total, segunda.total);
    assert_eq!((primera.datos.len(), segunda.datos.len()), (2, 2));
    assert!(primera.total > 4);
    assert!(
        primera
            .datos
            .iter()
            .all(|a| segunda.datos.iter().all(|b| a.id != b.id))
    );

    // --- Cada jefe ve lo de su departamento: sus datos y lo que hacen sus miembros.
    let de_ventas = servicio
        .consultar_auditoria(&jefe_ventas, &desde_inicio())
        .await
        .expect("auditoría del jefe de ventas");
    let miembros = [jefe_ventas_id, vendedor_id];
    assert!(de_ventas.total > 0 && de_ventas.total < todo.total);
    assert!(de_ventas.datos.iter().all(|a| {
        a.departamento.as_deref() == Some("VENT")
            || a.autor.as_ref().is_some_and(|u| miembros.contains(&u.id))
    }));
    // Lo que el administrador hizo sobre un dato de ventas.
    assert!(de_ventas.datos.iter().any(|a| {
        a.entidad == "ident_usuario_rol" && a.autor.as_ref().is_some_and(|u| u.id == admin_id)
    }));
    // Lo que intentó su vendedor, aunque no sea un dato de ningún departamento.
    assert!(de_ventas.datos.iter().any(|a| {
        a.entidad == "nucleo_auditoria"
            && a.resultado == "denegado"
            && a.autor.as_ref().is_some_and(|u| u.id == vendedor_id)
    }));
    // Nada de compras ni de la administración general.
    assert!(
        de_ventas
            .datos
            .iter()
            .all(|a| a.departamento.as_deref() != Some("COMP"))
    );
    assert!(!de_ventas.datos.iter().any(|a| {
        a.entidad == "ident_usuario"
            && a.entidad_id.as_deref() == Some(comprador_id.to_string().as_str())
    }));
    assert!(!de_ventas.datos.iter().any(|a| {
        a.accion == "inicio_sesion" && a.autor.as_ref().is_some_and(|u| u.id == admin_id)
    }));
    // Filtrar por otro departamento no le está permitido; por el suyo, sí.
    assert!(prohibido(
        &servicio
            .consultar_auditoria(
                &jefe_ventas,
                &FiltroConsulta {
                    departamento: Some("COMP"),
                    ..desde_inicio()
                }
            )
            .await
    ));
    let solo_ventas = servicio
        .consultar_auditoria(
            &jefe_ventas,
            &FiltroConsulta {
                departamento: Some("VENT"),
                ..desde_inicio()
            },
        )
        .await
        .expect("filtro por su departamento");
    // Alta del jefe, alta del vendedor y asignación del segundo rol.
    assert_eq!(solo_ventas.total, 3);
    // Filtrar por el administrador no le enseña lo que este hizo fuera de ventas.
    let del_admin = servicio
        .consultar_auditoria(
            &jefe_ventas,
            &FiltroConsulta {
                usuario_id: Some(admin_id),
                ..desde_inicio()
            },
        )
        .await
        .expect("filtro por autor");
    assert_eq!(del_admin.total, 1);
    assert_eq!(del_admin.datos[0].entidad, "ident_usuario_rol");
    // La jefa de compras no ve lo de ventas.
    let de_la_jefa = servicio
        .consultar_auditoria(&jefa_compras, &desde_inicio())
        .await
        .expect("auditoría de la jefa de compras");
    assert!(
        de_la_jefa
            .datos
            .iter()
            .all(|a| a.departamento.as_deref() != Some("VENT"))
    );
    assert!(
        de_la_jefa
            .datos
            .iter()
            .any(|a| a.entidad_id.as_deref() == Some(comprador_id.to_string().as_str()))
    );

    // --- Validaciones.
    assert!(no_valido(
        &servicio
            .consultar_auditoria(
                &admin,
                &FiltroConsulta {
                    hasta: Some(inicio),
                    ..desde_inicio()
                }
            )
            .await,
        "hasta"
    ));
    assert!(no_valido(
        &servicio
            .consultar_auditoria(
                &admin,
                &FiltroConsulta {
                    departamento: Some("NOEXISTE"),
                    ..desde_inicio()
                }
            )
            .await,
        "departamento"
    ));
    assert!(no_valido(
        &servicio
            .consultar_auditoria(
                &admin,
                &FiltroConsulta {
                    tam: 0,
                    ..desde_inicio()
                }
            )
            .await,
        "tam"
    ));

    // --- Cada consulta queda apuntada (P-05): las del administrador hasta aquí son seis.
    let consultas = servicio
        .consultar_auditoria(
            &admin,
            &FiltroConsulta {
                accion: Some(Accion::Consulta),
                entidad: Some("nucleo_auditoria"),
                usuario_id: Some(admin_id),
                resultado: Some(ResultadoAccion::Ok),
                ..desde_inicio()
            },
        )
        .await
        .expect("consultas apuntadas");
    assert_eq!(consultas.total, 6);
    assert!(consultas.datos[0].valores_despues.is_some());

    limpiar(&pool).await;
}
