//! Roles, catálogo de permisos y concesiones contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Todos los datos son ficticios (RF-06);
//! los usuarios y los roles de prueba se borran al empezar y al terminar. Las concesiones de
//! los roles de sistema no se tocan.

use chrono::Utc;
use ident::ModuloIdent;
use ident::gestion::{FiltroUsuarios, NuevaAsignacion};
use ident::permisos::{Ambito, Sujeto};
use ident::roles::{CambiosRol, EstadoAlta, NuevaConcesion, NuevoRol, Paginacion};
use ident::servicio::{NuevoUsuario, Origen, ServicioIdent, TipoSesion, TipoUsuario};
use nucleo::ErrorNucleo;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::registro::RegistroModulos;
use sqlx::MySqlPool;

const CLAVE: &str = "clave-inicial-de-prueba";
const ROL: &str = "PRUEBA_AUDITOR";

async fn limpiar(pool: &MySqlPool) {
    for sql in [
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login LIKE 'prueba-%@amason.example'",
        "DELETE rp FROM ident_rol_permiso rp JOIN ident_usuario u ON u.id = rp.concedido_por \
         WHERE u.login LIKE 'prueba-%@amason.example'",
        "DELETE FROM ident_rol WHERE codigo LIKE 'PRUEBA\\_%'",
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-%@amason.example'",
    ] {
        sqlx::query(sql).execute(pool).await.expect("limpieza");
    }
}

fn prohibido<T: std::fmt::Debug>(r: &Result<T, ErrorNucleo>) -> bool {
    matches!(r, Err(ErrorNucleo::Prohibido { .. }))
}

fn conflicto<T: std::fmt::Debug>(r: &Result<T, ErrorNucleo>) -> bool {
    matches!(r, Err(ErrorNucleo::Conflicto(_)))
}

fn no_valido<T: std::fmt::Debug>(r: &Result<T, ErrorNucleo>, campo: &str) -> bool {
    matches!(r, Err(ErrorNucleo::Validacion { campo: c, .. }) if c == campo)
}

fn no_encontrado<T: std::fmt::Debug>(r: &Result<T, ErrorNucleo>) -> bool {
    matches!(r, Err(ErrorNucleo::NoEncontrado(_)))
}

/// Inicia sesión y devuelve el token y el sujeto con sus roles de ese momento.
async fn entrar(servicio: &ServicioIdent, login: &str) -> (String, Sujeto) {
    let ahora = Utc::now();
    let origen = Origen {
        tipo: TipoSesion::Web,
        ip: Some("192.0.2.30"),
        agente: Some("pruebas"),
    };
    let sesion = servicio
        .iniciar_sesion(login, CLAVE, origen, ahora)
        .await
        .expect("inicio de sesión");
    let sujeto = servicio
        .validar_sesion(&sesion.token, ahora)
        .await
        .expect("sesión")
        .sujeto;
    (sesion.token, sujeto)
}

fn concesion<'a>(
    permiso: &'a str,
    departamento: Option<&'a str>,
    ambito: Ambito,
) -> NuevaConcesion<'a> {
    NuevaConcesion {
        permiso,
        departamento,
        ambito,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn roles_catalogos_y_concesiones() {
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
    let pag = Paginacion::default();

    // --- Preparación: superadministrador, administrador, jefe de ventas y un vendedor.
    let root_id = servicio
        .crear_primer_superadministrador("prueba-root@amason.example", "Prueba Raíz", CLAVE)
        .await
        .expect("primer superadministrador");
    let (_, root) = entrar(&servicio, "prueba-root@amason.example").await;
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
    let jefe_id = servicio
        .crear_usuario(
            &root,
            &alta(
                "prueba-jefe@amason.example",
                "Prueba Jefe",
                "JEFE_DEPTO",
                "VENT",
            ),
        )
        .await
        .expect("jefe");
    let vendedor_id = servicio
        .crear_usuario(
            &root,
            &alta(
                "prueba-vendedor@amason.example",
                "Prueba Vendedor",
                "VENTAS",
                "VENT",
            ),
        )
        .await
        .expect("vendedor");
    let (_, admin) = entrar(&servicio, "prueba-admin@amason.example").await;
    let (_, jefe) = entrar(&servicio, "prueba-jefe@amason.example").await;
    let (token_vendedor, vendedor) = entrar(&servicio, "prueba-vendedor@amason.example").await;

    // --- Catálogos: los consulta quien tiene `ident.permisos_ver` (administración y jefes).
    let roles = servicio
        .listar_roles(
            &admin,
            None,
            Paginacion {
                pagina: 1,
                tam: 200,
            },
            None,
        )
        .await
        .expect("roles");
    assert!(roles.total >= 12);
    let superadmin = roles
        .datos
        .iter()
        .find(|r| r.codigo == "SUPERADMIN")
        .expect("rol de sistema");
    assert!(superadmin.es_sistema);
    assert_eq!(superadmin.estado, "alta");
    assert!(servicio.listar_roles(&jefe, None, pag, None).await.is_ok());
    assert!(prohibido(
        &servicio.listar_roles(&vendedor, None, pag, None).await
    ));
    assert!(prohibido(
        &servicio.listar_departamentos(&vendedor, pag, None).await
    ));
    assert!(prohibido(
        &servicio.listar_permisos(&vendedor, None, pag, None).await
    ));
    assert!(prohibido(
        &servicio
            .listar_concesiones(&vendedor, "ADMIN", pag, None)
            .await
    ));
    let departamentos = servicio
        .listar_departamentos(&jefe, pag, None)
        .await
        .expect("departamentos");
    assert_eq!(departamentos.total, 6);
    assert_eq!(departamentos.datos[0].codigo, "ADM");
    let permisos = servicio
        .listar_permisos(
            &admin,
            Some("ident"),
            Paginacion { pagina: 2, tam: 5 },
            None,
        )
        .await
        .expect("permisos");
    assert_eq!((permisos.total, permisos.datos.len()), (13, 5));
    assert!(permisos.datos.iter().all(|p| p.modulo == "ident"));
    let de_admin = servicio
        .listar_concesiones(
            &admin,
            "ADMIN",
            Paginacion {
                pagina: 1,
                tam: 200,
            },
            None,
        )
        .await
        .expect("concesiones");
    assert!(de_admin.total >= 11);
    assert!(
        de_admin
            .datos
            .iter()
            .any(|c| c.permiso == "ident.auditoria_ver" && c.sensible && c.ambito == Ambito::Todos)
    );
    assert!(no_encontrado(
        &servicio
            .listar_concesiones(&admin, "PRUEBA_NO_EXISTE", pag, None)
            .await
    ));
    assert!(no_valido(
        &servicio
            .listar_roles(&admin, None, Paginacion { pagina: 0, tam: 10 }, None)
            .await,
        "pagina"
    ));

    // --- Crear roles (P-20): el administrador sí; el jefe no.
    let nuevo = NuevoRol {
        codigo: ROL,
        nombre: "  Auditor de prueba ",
        descripcion: Some("Rol ficticio para las pruebas"),
    };
    assert!(prohibido(&servicio.crear_rol(&jefe, &nuevo).await));
    servicio.crear_rol(&admin, &nuevo).await.expect("rol nuevo");
    assert!(conflicto(&servicio.crear_rol(&admin, &nuevo).await));
    assert!(no_valido(
        &servicio
            .crear_rol(
                &admin,
                &NuevoRol {
                    codigo: "prueba auditor",
                    ..nuevo.clone()
                }
            )
            .await,
        "codigo"
    ));
    assert!(no_valido(
        &servicio
            .crear_rol(
                &admin,
                &NuevoRol {
                    codigo: "PRUEBA_OTRO",
                    nombre: "   ",
                    descripcion: None
                }
            )
            .await,
        "nombre"
    ));

    // --- Modificar: nombre y descripción; nunca los de sistema.
    let cambio = CambiosRol {
        nombre: Some("Auditor interno de prueba"),
        descripcion: Some(""),
    };
    assert!(prohibido(
        &servicio.modificar_rol(&jefe, ROL, &cambio).await
    ));
    servicio
        .modificar_rol(&admin, ROL, &cambio)
        .await
        .expect("modificación");
    let creado = servicio
        .listar_roles(
            &admin,
            Some(EstadoAlta::Alta),
            Paginacion {
                pagina: 1,
                tam: 200,
            },
            None,
        )
        .await
        .expect("roles")
        .datos
        .into_iter()
        .find(|r| r.codigo == ROL)
        .expect("el rol nuevo");
    assert_eq!(creado.nombre, "Auditor interno de prueba");
    assert_eq!(creado.descripcion, None);
    assert!(!creado.es_sistema);
    assert!(conflicto(
        &servicio.modificar_rol(&root, "VENTAS", &cambio).await
    ));
    assert!(no_encontrado(
        &servicio
            .modificar_rol(&admin, "PRUEBA_NO_EXISTE", &cambio)
            .await
    ));
    assert!(no_valido(
        &servicio
            .modificar_rol(&admin, ROL, &CambiosRol::default())
            .await,
        "nombre"
    ));

    // --- Conceder permisos (P-04): administración; lo reservado, solo el superadministrador.
    let ver_usuarios = concesion("ident.usuarios_ver", None, Ambito::Todos);
    assert!(prohibido(
        &servicio.conceder_permiso(&jefe, ROL, &ver_usuarios).await
    ));
    let concesion_ver = servicio
        .conceder_permiso(&admin, ROL, &ver_usuarios)
        .await
        .expect("concesión");
    assert!(conflicto(
        &servicio.conceder_permiso(&admin, ROL, &ver_usuarios).await
    ));
    assert!(no_valido(
        &servicio
            .conceder_permiso(
                &admin,
                ROL,
                &concesion("ident.no_existe", None, Ambito::Todos)
            )
            .await,
        "permiso"
    ));
    assert!(no_valido(
        &servicio
            .conceder_permiso(
                &admin,
                ROL,
                &concesion("ident.usuarios_crear", Some("NOEXISTE"), Ambito::Todos)
            )
            .await,
        "departamento"
    ));
    assert!(no_encontrado(
        &servicio
            .conceder_permiso(&admin, "PRUEBA_NO_EXISTE", &ver_usuarios)
            .await
    ));
    // P-07: el superadministrador no recibe concesiones, ni siquiera de otro superadministrador.
    assert!(no_valido(
        &servicio
            .conceder_permiso(&root, "SUPERADMIN", &ver_usuarios)
            .await,
        "rol"
    ));
    // P-05: lo sensible no entra en el acceso transversal de los jefes.
    assert!(no_valido(
        &servicio
            .conceder_permiso(
                &root,
                "JEFE_DEPTO",
                &concesion("ident.auditoria_ver", Some("VENT"), Ambito::Todos)
            )
            .await,
        "ambito"
    ));
    // P-04 y P-07: gestionar permisos y cambiar parámetros, solo el superadministrador.
    let gestionar = concesion("ident.permisos_gestionar", None, Ambito::Todos);
    assert!(prohibido(
        &servicio.conceder_permiso(&admin, ROL, &gestionar).await
    ));
    assert!(prohibido(
        &servicio
            .conceder_permiso(
                &admin,
                "ADMIN",
                &concesion("ident.parametros_gestionar", None, Ambito::Todos)
            )
            .await
    ));
    let concesion_gestionar = servicio
        .conceder_permiso(&root, ROL, &gestionar)
        .await
        .expect("concesión reservada");
    // Una concesión solo para quienes tienen el rol en un departamento.
    servicio
        .conceder_permiso(
            &admin,
            ROL,
            &concesion(
                "ident.usuarios_crear",
                Some("VENT"),
                Ambito::DepartamentoPropio,
            ),
        )
        .await
        .expect("concesión por departamento");
    let del_rol = servicio
        .listar_concesiones(&jefe, ROL, pag, None)
        .await
        .expect("concesiones del rol");
    assert_eq!(del_rol.total, 3);
    assert!(del_rol.datos.iter().any(|c| c.id == concesion_ver
        && c.permiso == "ident.usuarios_ver"
        && c.departamento.is_none()
        && !c.sensible));
    assert!(del_rol.datos.iter().any(|c| {
        c.permiso == "ident.usuarios_crear"
            && c.departamento.as_deref() == Some("VENT")
            && c.ambito == Ambito::DepartamentoPropio
    }));

    // --- Efecto inmediato (P-21): con el rol nuevo, el vendedor ya ve usuarios.
    let todos = FiltroUsuarios::default();
    assert!(prohibido(
        &servicio.listar_usuarios(&vendedor, &todos).await
    ));
    let asignacion = servicio
        .asignar_rol(
            &admin,
            vendedor_id,
            &NuevaAsignacion {
                rol: ROL,
                departamento: None,
                hasta: None,
            },
            Utc::now(),
        )
        .await
        .expect("asignación del rol nuevo");
    let vendedor = servicio
        .validar_sesion(&token_vendedor, Utc::now())
        .await
        .expect("sesión")
        .sujeto;
    assert!(servicio.listar_usuarios(&vendedor, &todos).await.is_ok());

    // --- Un rol que alguien tiene asignado no se da de baja.
    assert!(prohibido(&servicio.dar_de_baja_rol(&jefe, ROL).await));
    assert!(conflicto(&servicio.dar_de_baja_rol(&admin, ROL).await));

    // --- Retirar permisos: lo reservado, solo el superadministrador; el resto, administración.
    assert!(prohibido(
        &servicio.retirar_permiso(&jefe, ROL, concesion_ver).await
    ));
    assert!(prohibido(
        &servicio
            .retirar_permiso(&admin, ROL, concesion_gestionar)
            .await
    ));
    assert!(no_encontrado(
        &servicio
            .retirar_permiso(&admin, "VENTAS", concesion_ver)
            .await
    ));
    assert!(no_encontrado(
        &servicio.retirar_permiso(&admin, ROL, u64::MAX).await
    ));
    servicio
        .retirar_permiso(&root, ROL, concesion_gestionar)
        .await
        .expect("retirada reservada");
    servicio
        .retirar_permiso(&admin, ROL, concesion_ver)
        .await
        .expect("retirada");
    // Sin volver a iniciar sesión, el vendedor deja de ver usuarios (P-21).
    assert!(prohibido(
        &servicio.listar_usuarios(&vendedor, &todos).await
    ));
    assert!(no_encontrado(
        &servicio.retirar_permiso(&admin, ROL, concesion_ver).await
    ));

    // --- Baja y reactivación del rol, ya sin titulares.
    servicio
        .retirar_rol(&admin, vendedor_id, asignacion, Utc::now())
        .await
        .expect("retirada del rol");
    servicio
        .dar_de_baja_rol(&admin, ROL)
        .await
        .expect("baja del rol");
    assert!(conflicto(&servicio.dar_de_baja_rol(&admin, ROL).await));
    let de_baja = servicio
        .listar_roles(&admin, Some(EstadoAlta::Baja), pag, None)
        .await
        .expect("roles de baja");
    assert!(de_baja.datos.iter().any(|r| r.codigo == ROL));
    // A un rol de baja no se le conceden permisos ni se asigna a nadie.
    assert!(conflicto(
        &servicio.conceder_permiso(&admin, ROL, &ver_usuarios).await
    ));
    assert!(no_valido(
        &servicio
            .asignar_rol(
                &admin,
                vendedor_id,
                &NuevaAsignacion {
                    rol: ROL,
                    departamento: None,
                    hasta: None
                },
                Utc::now()
            )
            .await,
        "rol"
    ));
    servicio
        .reactivar_rol(&admin, ROL)
        .await
        .expect("reactivación");
    assert!(conflicto(&servicio.reactivar_rol(&admin, ROL).await));
    // Conserva la concesión que le quedaba.
    let del_rol = servicio
        .listar_concesiones(&admin, ROL, pag, None)
        .await
        .expect("concesiones del rol");
    assert_eq!(del_rol.total, 1);
    // Los roles de sistema no se dan de baja, ni por el superadministrador.
    assert!(conflicto(&servicio.dar_de_baja_rol(&root, "VENTAS").await));
    assert!(no_encontrado(
        &servicio.dar_de_baja_rol(&admin, "PRUEBA_NO_EXISTE").await
    ));

    // --- Auditoría (RF-106, P-22): queda lo hecho y lo denegado.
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
    // Alta, modificación, baja y reactivación del rol.
    assert_eq!(apuntes("ok", "ident_rol").await, 4);
    assert_eq!(apuntes("denegado", "ident_rol").await, 3);
    // Tres concesiones y dos retiradas.
    assert_eq!(apuntes("ok", "ident_rol_permiso").await, 5);
    assert_eq!(apuntes("denegado", "ident_rol_permiso").await, 5);

    limpiar(&pool).await;
}
