//! Casos de uso de identidad contra una MariaDB real, de principio a fin.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Todos los datos son ficticios (RF-06) y
//! los usuarios de prueba se borran al empezar y al terminar.

use chrono::{Duration, Utc};
use ident::ModuloIdent;
use ident::servicio::{NuevoUsuario, Origen, ServicioIdent, TipoSesion, TipoUsuario};
use nucleo::ErrorNucleo;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::registro::RegistroModulos;
use sqlx::MySqlPool;

const CLAVE_INICIAL: &str = "clave-inicial-de-prueba";
const CLAVE_NUEVA: &str = "otra-clave-bastante-larga";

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
        ip: Some("192.0.2.10"),
        agente: Some("pruebas"),
    }
}

fn es_no_autenticado<T: std::fmt::Debug>(r: Result<T, ErrorNucleo>) -> bool {
    matches!(r, Err(ErrorNucleo::NoAutenticado))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sesiones_contrasenas_y_altas() {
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
    let root = "prueba-root@amason.example";

    // --- Primer superadministrador: solo una vez.
    servicio
        .crear_primer_superadministrador(
            " Prueba-Root@Amason.Example ",
            "Raíz de prueba",
            CLAVE_INICIAL,
        )
        .await
        .expect("primer superadministrador");
    let repetido = servicio
        .crear_primer_superadministrador("prueba-otro@amason.example", "Otro", CLAVE_INICIAL)
        .await;
    assert!(matches!(repetido, Err(ErrorNucleo::Conflicto(_))));

    // --- Inicio de sesión: fallos sin llegar al bloqueo, cuenta desconocida y acierto.
    for _ in 0..4 {
        assert!(es_no_autenticado(
            servicio
                .iniciar_sesion(root, "clave-equivocada", web(), ahora)
                .await
        ));
    }
    assert!(es_no_autenticado(
        servicio
            .iniciar_sesion("prueba-nadie@amason.example", CLAVE_INICIAL, web(), ahora)
            .await
    ));
    let sesion_root = servicio
        .iniciar_sesion(root, CLAVE_INICIAL, web(), ahora)
        .await
        .expect("inicio de sesión");
    assert!(sesion_root.debe_cambiar_clave);
    assert_eq!(sesion_root.expira_en, ahora + Duration::hours(8));
    let valida_root = servicio
        .validar_sesion(&sesion_root.token, ahora)
        .await
        .expect("sesión válida");
    assert!(valida_root.sujeto.es_superadministrador());
    // Token inventado o caducado: no vale.
    assert!(es_no_autenticado(
        servicio.validar_sesion(&"0".repeat(64), ahora).await
    ));
    assert!(es_no_autenticado(
        servicio
            .validar_sesion(&sesion_root.token, ahora + Duration::hours(9))
            .await
    ));

    // --- Cambio de contraseña propio.
    let mala = servicio
        .cambiar_clave(&valida_root, "no-es-la-actual", CLAVE_NUEVA, ahora)
        .await;
    assert!(matches!(mala, Err(ErrorNucleo::Validacion { .. })));
    let corta = servicio
        .cambiar_clave(&valida_root, CLAVE_INICIAL, "corta", ahora)
        .await;
    assert!(matches!(corta, Err(ErrorNucleo::Validacion { .. })));
    servicio
        .cambiar_clave(&valida_root, CLAVE_INICIAL, CLAVE_NUEVA, ahora)
        .await
        .expect("cambio de contraseña");
    assert!(es_no_autenticado(
        servicio
            .iniciar_sesion(root, CLAVE_INICIAL, web(), ahora)
            .await
    ));
    let otra = servicio
        .iniciar_sesion(root, CLAVE_NUEVA, web(), ahora)
        .await
        .expect("entra con la nueva");
    assert!(!otra.debe_cambiar_clave);
    let actor_root = valida_root.sujeto.clone();

    // --- Altas (PI-68): administración y jefatura; la jefatura, solo en su departamento.
    let alta =
        |login: &'static str, rol: &'static str, departamento: Option<&'static str>| NuevoUsuario {
            login,
            nombre_visible: "Usuario de prueba",
            tipo: TipoUsuario::Interno,
            rol,
            departamento,
            clave_inicial: CLAVE_INICIAL,
        };
    let admin_id = servicio
        .crear_usuario(
            &actor_root,
            &alta("prueba-admin@amason.example", "ADMIN", Some("ADM")),
        )
        .await
        .expect("alta de administrador");
    servicio
        .crear_usuario(
            &actor_root,
            &alta("prueba-jefe@amason.example", "JEFE_DEPTO", Some("VENT")),
        )
        .await
        .expect("alta de jefe");

    let sujeto_de = |login: &'static str| {
        let servicio = servicio.clone();
        async move {
            let s = servicio
                .iniciar_sesion(login, CLAVE_INICIAL, web(), ahora)
                .await
                .expect("inicio de sesión");
            servicio
                .validar_sesion(&s.token, ahora)
                .await
                .expect("sesión")
                .sujeto
        }
    };
    let jefe = sujeto_de("prueba-jefe@amason.example").await;
    let admin = sujeto_de("prueba-admin@amason.example").await;
    assert_eq!(admin.usuario_id, admin_id);

    let vendedor_id = servicio
        .crear_usuario(
            &jefe,
            &alta("prueba-vendedor@amason.example", "VENTAS", Some("VENT")),
        )
        .await
        .expect("el jefe da de alta en su departamento");
    let fuera = servicio
        .crear_usuario(
            &jefe,
            &alta("prueba-compras@amason.example", "COMPRAS", Some("COMP")),
        )
        .await;
    assert!(matches!(fuera, Err(ErrorNucleo::Prohibido { .. })));
    let escalada = servicio
        .crear_usuario(
            &jefe,
            &alta("prueba-escalada@amason.example", "ADMIN", Some("VENT")),
        )
        .await;
    assert!(matches!(escalada, Err(ErrorNucleo::Prohibido { .. })));
    let super_por_admin = servicio
        .crear_usuario(
            &admin,
            &alta("prueba-super@amason.example", "SUPERADMIN", None),
        )
        .await;
    assert!(matches!(
        super_por_admin,
        Err(ErrorNucleo::Prohibido { .. })
    ));
    let duplicado = servicio
        .crear_usuario(
            &admin,
            &alta("Prueba-Vendedor@amason.example", "VENTAS", Some("VENT")),
        )
        .await;
    assert!(matches!(duplicado, Err(ErrorNucleo::Conflicto(_))));
    let rol_falso = servicio
        .crear_usuario(&admin, &alta("prueba-x@amason.example", "NO_EXISTE", None))
        .await;
    assert!(matches!(rol_falso, Err(ErrorNucleo::Validacion { .. })));
    let sin_permiso = servicio
        .crear_usuario(
            &sujeto_de("prueba-vendedor@amason.example").await,
            &alta("prueba-y@amason.example", "VENTAS", Some("VENT")),
        )
        .await;
    assert!(matches!(sin_permiso, Err(ErrorNucleo::Prohibido { .. })));

    // --- Bloqueo temporal: cinco fallos bloquean quince minutos aunque después se acierte.
    let vendedor = "prueba-vendedor@amason.example";
    for _ in 0..5 {
        assert!(es_no_autenticado(
            servicio
                .iniciar_sesion(vendedor, "clave-equivocada", web(), ahora)
                .await
        ));
    }
    assert!(es_no_autenticado(
        servicio
            .iniciar_sesion(vendedor, CLAVE_INICIAL, web(), ahora)
            .await
    ));
    let tras_bloqueo = ahora + Duration::minutes(16);
    let sesion_vendedor = servicio
        .iniciar_sesion(vendedor, CLAVE_INICIAL, web(), tras_bloqueo)
        .await
        .expect("entra al vencer el bloqueo");

    // --- Restablecer contraseña (PI-69): solo administración; cierra las sesiones del usuario.
    let por_jefe = servicio
        .restablecer_clave(&jefe, vendedor_id, CLAVE_NUEVA, tras_bloqueo)
        .await;
    assert!(matches!(por_jefe, Err(ErrorNucleo::Prohibido { .. })));
    let a_root = servicio
        .restablecer_clave(&admin, actor_root.usuario_id, CLAVE_INICIAL, tras_bloqueo)
        .await;
    assert!(matches!(a_root, Err(ErrorNucleo::Prohibido { .. })));
    servicio
        .restablecer_clave(&admin, vendedor_id, CLAVE_NUEVA, tras_bloqueo)
        .await
        .expect("administración restablece");
    assert!(es_no_autenticado(
        servicio
            .validar_sesion(&sesion_vendedor.token, tras_bloqueo)
            .await
    ));
    let de_nuevo = servicio
        .iniciar_sesion(vendedor, CLAVE_NUEVA, web(), tras_bloqueo)
        .await
        .expect("entra con la restablecida");
    assert!(de_nuevo.debe_cambiar_clave);

    // --- Cierre de sesión.
    servicio
        .cerrar_sesion(&de_nuevo.token, tras_bloqueo)
        .await
        .expect("cierre");
    assert!(es_no_autenticado(
        servicio.validar_sesion(&de_nuevo.token, tras_bloqueo).await
    ));
    servicio
        .cerrar_sesion(&de_nuevo.token, tras_bloqueo)
        .await
        .expect("cerrar dos veces no falla");

    // --- Aplicación: el token se renueva y reutilizar el viejo revoca la sesión entera.
    let app = Origen {
        tipo: TipoSesion::Aplicacion,
        ip: None,
        agente: Some("app de pruebas"),
    };
    let primera = servicio
        .iniciar_sesion(root, CLAVE_NUEVA, app, ahora)
        .await
        .expect("sesión de aplicación");
    assert_eq!(primera.expira_en, ahora + Duration::days(30));
    let segunda = servicio
        .renovar_sesion(&primera.token, ahora + Duration::days(1))
        .await
        .expect("renovación");
    assert_ne!(primera.token, segunda.token);
    assert!(servicio.validar_sesion(&segunda.token, ahora).await.is_ok());
    assert!(es_no_autenticado(
        servicio.renovar_sesion(&primera.token, ahora).await
    ));
    assert!(es_no_autenticado(
        servicio.validar_sesion(&segunda.token, ahora).await
    ));
    // Una sesión web no se renueva.
    assert!(es_no_autenticado(
        servicio.renovar_sesion(&otra.token, ahora).await
    ));

    // --- Auditoría: queda rastro de fallos, accesos y altas, y ningún secreto.
    let (fallos,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE modulo = 'ident' \
         AND accion = 'fallo_sesion' AND usuario_id = ?",
    )
    .bind(actor_root.usuario_id)
    .fetch_one(&pool)
    .await
    .expect("auditoría");
    assert!(fallos >= 5, "fallos anotados: {fallos}");
    let (denegadas,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE modulo = 'ident' AND accion = 'alta' \
         AND resultado = 'denegado' AND usuario_id = ?",
    )
    .bind(jefe.usuario_id)
    .fetch_one(&pool)
    .await
    .expect("auditoría");
    assert_eq!(denegadas, 2);
    let (con_secretos,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE modulo = 'ident' AND ( \
         valores_despues LIKE CONCAT('%', ?, '%') OR valores_despues LIKE CONCAT('%', ?, '%') \
         OR valores_despues LIKE CONCAT('%', ?, '%') OR valores_despues LIKE '%argon2%')",
    )
    .bind(CLAVE_INICIAL)
    .bind(CLAVE_NUEVA)
    .bind(&segunda.token)
    .fetch_one(&pool)
    .await
    .expect("auditoría");
    assert_eq!(con_secretos, 0);
    // En la tabla de sesiones no hay ningún token en claro.
    let (en_claro,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM ident_sesion WHERE token_hash IN (?, ?, ?)")
            .bind(&sesion_root.token)
            .bind(&primera.token)
            .bind(&segunda.token)
            .fetch_one(&pool)
            .await
            .expect("sesiones");
    assert_eq!(en_claro, 0);

    limpiar(&pool).await;
}
