//! Casos de prueba de identidad, permisos y auditoría contra una MariaDB real (plan de pruebas
//! del bloque de David, `pruebas/modulos/ident.md`: RF-11, RF-14, RF-16, RF-94, RF-106, RNF-05,
//! RNF-13, §8.1).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): usuarios, roles y
//! apuntes de la prueba se borran al empezar y al terminar.
//!
//! Ya cubiertos por otras pruebas: T-IDENT-A01 y A02 (`contrasenas::pruebas`), A03
//! (`bloqueo::pruebas`), A04 y A06 (`permisos::pruebas`), A10 (`cache_sesiones_real`), D01 y D03
//! (`ident_real`, `qa_sesiones_real`) y E08 (`qa_permisos_real`). T-IDENT-A07 lo sustituye RF-149
//! (privilegios por carpeta, `docs_casos_real`). T-IDENT-F04 [PROVISIONAL · PI-94] no aplica: no
//! hay tarea de purga de la auditoría. T-IDENT-F05 está pendiente de decidir.
//!
//! Defectos (corregidos):
//! - QA-57: el alta de usuario devuelve los errores de validación con el nombre interno del
//!   campo (`login`, `contrasena`), no con el de la petición (`correo`, `contrasena_inicial`).
//! - QA-58: el listado de usuarios no filtra por rol.

mod qa_comun;

use std::panic::{AssertUnwindSafe, resume_unwind};
use std::time::{Duration, Instant};

use axum::http::{Method, StatusCode};
use chrono::{Duration as Dias, Utc};
use futures_util::FutureExt;
use qa_comun::{CLAVE_NUEVA, Entorno, Respuesta};
use serde_json::{Value, json};

/// Las pruebas comparten usuarios y datos: una cada vez.
static TURNO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const USUARIOS: &str = "/api/v1/ident/usuarios";
const ROLES: &str = "/api/v1/ident/roles";
const SESION: &str = "/api/v1/ident/sesion";
const AUDITORIA: &str = "/api/v1/ident/auditoria";
const PARAMETROS: &str = "/api/v1/ident/parametros";
/// Parámetro entero que la prueba cambia y deja como estaba.
const PARAMETRO: &str = "docs.papelera_dias";

async fn limpiar(e: &Entorno) {
    let usuarios = format!("{}%", e.prefijo);
    let roles = format!("{}%", e.prefijo_rol.replace('_', "\\_"));
    for (sql, patron) in [
        (
            "DELETE a FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
             WHERE u.login LIKE ?",
            usuarios.as_str(),
        ),
        (
            "DELETE s FROM ident_sesion s JOIN ident_usuario u ON u.id = s.usuario_id \
             WHERE u.login LIKE ?",
            usuarios.as_str(),
        ),
        (
            "DELETE ur FROM ident_usuario_rol ur JOIN ident_rol r ON r.id = ur.rol_id \
             WHERE r.codigo LIKE ?",
            roles.as_str(),
        ),
        (
            "DELETE rp FROM ident_rol_permiso rp JOIN ident_rol r ON r.id = rp.rol_id \
             WHERE r.codigo LIKE ?",
            roles.as_str(),
        ),
        // Los usuarios de la prueba que crearon a otros: se suelta la referencia para borrarlos.
        (
            "UPDATE ident_usuario SET creado_por = NULL, actualizado_por = NULL \
             WHERE login LIKE ?",
            usuarios.as_str(),
        ),
    ] {
        sqlx::query(sql)
            .bind(patron)
            .execute(&e.pool)
            .await
            .expect("limpieza");
    }
    e.limpiar().await;
}

async fn probar(caso: impl AsyncFnOnce(&Entorno)) {
    let _turno = TURNO.lock().await;
    let Some(e) = qa_comun::preparar("identcasos").await else {
        return;
    };
    let parametro = valor_parametro(&e).await;
    limpiar(&e).await;
    let resultado = AssertUnwindSafe(caso(&e)).catch_unwind().await;
    sqlx::query("UPDATE nucleo_parametro SET valor = ? WHERE clave = ?")
        .bind(&parametro)
        .bind(PARAMETRO)
        .execute(&e.pool)
        .await
        .expect("devuelve el parámetro a su valor");
    limpiar(&e).await;
    if let Err(fallo) = resultado {
        resume_unwind(fallo);
    }
}

async fn valor_parametro(e: &Entorno) -> String {
    sqlx::query_scalar("SELECT valor FROM nucleo_parametro WHERE clave = ?")
        .bind(PARAMETRO)
        .fetch_one(&e.pool)
        .await
        .expect("parámetro de la prueba")
}

/// Da de alta un trabajador, entra con él y devuelve su id y su token.
async fn sesion(
    e: &Entorno,
    raiz: &str,
    nombre: &str,
    rol: &str,
    departamento: Option<&str>,
) -> (String, String) {
    let correo = e.interno(nombre);
    let id = e.alta(raiz, &correo, "interno", rol, departamento).await;
    (id, e.entrar(&correo).await)
}

fn problema(r: &Respuesta, estado: StatusCode, codigo: &str, campo: Option<&str>) {
    assert_eq!(r.status, estado, "{}", r.cuerpo);
    assert_eq!(r.tipo(), "application/problem+json");
    assert_eq!(r.cuerpo["status"], estado.as_u16());
    assert_eq!(r.cuerpo["codigo"], codigo, "{}", r.cuerpo);
    for texto in ["title", "detail"] {
        assert!(r.cuerpo[texto].as_str().is_some_and(|s| !s.is_empty()));
    }
    if let Some(campo) = campo {
        assert_eq!(r.cuerpo["campo"], campo, "{}", r.cuerpo);
    }
}

async fn exito(
    e: &Entorno,
    metodo: Method,
    ruta: &str,
    token: &str,
    cuerpo: Option<Value>,
    estado: StatusCode,
) -> Value {
    let r = e.pedir(metodo.clone(), ruta, Some(token), cuerpo).await;
    assert_eq!(r.status, estado, "{metodo} {ruta}: {}", r.cuerpo);
    r.cuerpo
}

fn elementos(pagina: &Value) -> &Vec<Value> {
    pagina["datos"].as_array().expect("datos")
}

fn ids(pagina: &Value) -> Vec<String> {
    elementos(pagina)
        .iter()
        .map(|u| u["id"].as_str().expect("id").to_string())
        .collect()
}

/// Crea un rol de la prueba y devuelve su código.
async fn rol(e: &Entorno, token: &str, sufijo: &str) -> String {
    let codigo = format!("{}{sufijo}", e.prefijo_rol);
    let r = e
        .pedir(
            Method::POST,
            ROLES,
            Some(token),
            Some(json!({ "codigo": codigo, "nombre": format!("Rol de QA {sufijo}") })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    codigo
}

async fn conceder(e: &Entorno, token: &str, rol: &str, permiso: &str, ambito: &str) -> Respuesta {
    e.pedir(
        Method::POST,
        &format!("{ROLES}/{rol}/permisos"),
        Some(token),
        Some(json!({ "permiso": permiso, "ambito": ambito })),
    )
    .await
}

async fn concesiones(e: &Entorno, token: &str, rol: &str) -> Vec<Value> {
    let pagina = exito(
        e,
        Method::GET,
        &format!("{ROLES}/{rol}/permisos?tam=200"),
        token,
        None,
        StatusCode::OK,
    )
    .await;
    elementos(&pagina).clone()
}

async fn auditoria(e: &Entorno, token: &str, filtro: &str) -> Value {
    exito(
        e,
        Method::GET,
        &format!("{AUDITORIA}?tam=200&{filtro}"),
        token,
        None,
        StatusCode::OK,
    )
    .await
}

async fn permisos_de_sesion(e: &Entorno, token: &str) -> Vec<String> {
    let s = exito(e, Method::GET, SESION, token, None, StatusCode::OK).await;
    s["permisos"]
        .as_array()
        .expect("permisos")
        .iter()
        .map(|p| p.as_str().expect("permiso").to_string())
        .collect()
}

// ---------------------------------------------------------------------------------------------
// A. Dominio (lo que depende de los datos guardados)
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn p19_un_rol_con_fecha_de_fin_vencida_no_da_permisos() {
    // T-IDENT-A05
    probar(async |e| {
        let raiz = e.raiz().await;
        let (id, _) = sesion(e, &raiz, "vendedora", "VENTAS", Some("VENT")).await;
        let hoy = Utc::now().date_naive();
        let r = exito(
            e,
            Method::POST,
            &format!("{USUARIOS}/{id}/roles"),
            &raiz,
            Some(json!({ "rol": "JEFE_DEPTO", "departamento": "VENT", "hasta": hoy.to_string() })),
            StatusCode::CREATED,
        )
        .await;
        let asignacion = r["id"].as_str().expect("asignación").to_string();
        let correo = e.interno("vendedora");
        let token = e.token(&correo, CLAVE_NUEVA).await;
        assert!(
            permisos_de_sesion(e, &token)
                .await
                .contains(&"ident.usuarios_crear".into())
        );

        // La fecha de fin ya pasó (se simula moviéndola a ayer en su propia tabla).
        sqlx::query("UPDATE ident_usuario_rol SET desde = ?, hasta = ? WHERE id = ?")
            .bind(hoy - Dias::days(10))
            .bind(hoy - Dias::days(1))
            .bind(asignacion.parse::<u64>().expect("id"))
            .execute(&e.pool)
            .await
            .expect("vence la asignación");
        let token = e.token(&correo, CLAVE_NUEVA).await;
        let permisos = permisos_de_sesion(e, &token).await;
        assert!(
            !permisos.contains(&"ident.usuarios_crear".into()),
            "{permisos:?}"
        );
        let r = e
            .pedir(
                Method::POST,
                USUARIOS,
                Some(&token),
                Some(json!({
                    "correo": e.interno("nueva"),
                    "nombre_visible": "QA nueva",
                    "tipo": "interno",
                    "rol": "VENTAS",
                    "departamento": "VENT",
                    "contrasena_inicial": qa_comun::CLAVE_INICIAL,
                })),
            )
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
    })
    .await;
}

#[tokio::test]
async fn p05_un_permiso_sensible_no_entra_en_el_acceso_transversal_del_jefe() {
    // T-IDENT-A08
    probar(async |e| {
        let raiz = e.raiz().await;
        // Ninguna concesión vigente da a los jefes un permiso sensible en todos los departamentos.
        for c in concesiones(e, &raiz, "JEFE_DEPTO").await {
            assert!(
                !(c["sensible"] == true && c["ambito"] == "todos"),
                "concesión sensible transversal: {c}"
            );
        }
        // Y no se puede conceder.
        let r = conceder(e, &raiz, "JEFE_DEPTO", "ident.auditoria_ver", "todos").await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("ambito"),
        );
    })
    .await;
}

#[tokio::test]
async fn p07_el_administrador_no_crea_superadministradores_ni_toca_parametros() {
    // T-IDENT-A09, T-IDENT-E04
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, admin) = sesion(e, &raiz, "admin", "ADMIN", Some("ADM")).await;
        let r = e
            .pedir(
                Method::POST,
                USUARIOS,
                Some(&admin),
                Some(json!({
                    "correo": e.interno("otro-root"),
                    "nombre_visible": "QA otro superadministrador",
                    "tipo": "interno",
                    "rol": "SUPERADMIN",
                    "departamento": null,
                    "contrasena_inicial": qa_comun::CLAVE_INICIAL,
                })),
            )
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);

        let sesion_raiz = exito(e, Method::GET, SESION, &raiz, None, StatusCode::OK).await;
        let raiz_id = sesion_raiz["usuario"]["id"]
            .as_str()
            .expect("id")
            .to_string();
        let r = e
            .pedir(
                Method::PATCH,
                &format!("{USUARIOS}/{raiz_id}"),
                Some(&admin),
                Some(json!({ "nombre_visible": "Cambiado por administración" })),
            )
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        let r = e
            .pedir(
                Method::POST,
                &format!("{USUARIOS}/{raiz_id}/restablecer-contrasena"),
                Some(&admin),
                Some(json!({ "contrasena_nueva": "otra-clave-larga-de-qa" })),
            )
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        let r = e
            .pedir(
                Method::PATCH,
                &format!("{PARAMETROS}/{PARAMETRO}"),
                Some(&admin),
                Some(json!({ "valor": "9" })),
            )
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// B. Repositorio
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn rf11_un_correo_repetido_sin_distinguir_mayusculas_da_409() {
    // T-IDENT-B01
    probar(async |e| {
        let raiz = e.raiz().await;
        let correo = e.interno("unico");
        e.alta(&raiz, &correo, "interno", "VENTAS", Some("VENT"))
            .await;
        let r = e
            .pedir(
                Method::POST,
                USUARIOS,
                Some(&raiz),
                Some(json!({
                    "correo": correo.to_uppercase(),
                    "nombre_visible": "QA repetido",
                    "tipo": "interno",
                    "rol": "VENTAS",
                    "departamento": "VENT",
                    "contrasena_inicial": qa_comun::CLAVE_INICIAL,
                })),
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
    })
    .await;
}

#[tokio::test]
async fn pi98_la_baja_conserva_al_usuario_y_solo_se_elimina_sin_historial() {
    // T-IDENT-B02
    probar(async |e| {
        let raiz = e.raiz().await;
        let sin_historial = e
            .alta(
                &raiz,
                &e.interno("sin-historial"),
                "interno",
                "VENTAS",
                Some("VENT"),
            )
            .await;
        let ruta = format!("{USUARIOS}/{sin_historial}");

        // Eliminar sin dar de baja antes no vale.
        let r = e
            .pedir(Method::POST, &format!("{ruta}/eliminar"), Some(&raiz), None)
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);

        exito(
            e,
            Method::DELETE,
            &ruta,
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let bajas = exito(
            e,
            Method::GET,
            &format!("{USUARIOS}?estado=baja&buscar=sin-historial"),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(ids(&bajas), std::slice::from_ref(&sin_historial));
        exito(
            e,
            Method::POST,
            &format!("{ruta}/reactivar"),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let activos = exito(
            e,
            Method::GET,
            &format!("{USUARIOS}?estado=activo&buscar=sin-historial"),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(ids(&activos), std::slice::from_ref(&sin_historial));

        exito(
            e,
            Method::DELETE,
            &ruta,
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        exito(
            e,
            Method::POST,
            &format!("{ruta}/eliminar"),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let r = e.pedir(Method::DELETE, &ruta, Some(&raiz), None).await;
        problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);

        // Quien ha dado de alta a otro tiene historial que conservar: se queda de baja.
        let (jefe, token_jefe) = sesion(e, &raiz, "jefe", "JEFE_DEPTO", Some("VENT")).await;
        e.alta(
            &token_jefe,
            &e.interno("de-jefe"),
            "interno",
            "VENTAS",
            Some("VENT"),
        )
        .await;
        let ruta = format!("{USUARIOS}/{jefe}");
        exito(
            e,
            Method::DELETE,
            &ruta,
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let r = e
            .pedir(Method::POST, &format!("{ruta}/eliminar"), Some(&raiz), None)
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
    })
    .await;
}

#[tokio::test]
async fn rf14_conceder_y_retirar_un_permiso_sin_duplicar() {
    // T-IDENT-B03
    probar(async |e| {
        let raiz = e.raiz().await;
        let codigo = rol(e, &raiz, "CONCESION").await;
        let r = conceder(e, &raiz, &codigo, "ident.usuarios_ver", "propio").await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let concesion = r.cuerpo["id"].as_str().expect("id").to_string();
        let r = conceder(e, &raiz, &codigo, "ident.usuarios_ver", "propio").await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let lista = concesiones(e, &raiz, &codigo).await;
        assert_eq!(lista.len(), 1, "{lista:?}");
        assert_eq!(lista[0]["permiso"], "ident.usuarios_ver");
        assert_eq!(lista[0]["ambito"], "propio");

        exito(
            e,
            Method::DELETE,
            &format!("{ROLES}/{codigo}/permisos/{concesion}"),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        assert!(concesiones(e, &raiz, &codigo).await.is_empty());
    })
    .await;
}

#[tokio::test]
async fn p20_los_roles_nuevos_se_dan_de_baja_y_los_del_sistema_no() {
    // T-IDENT-B04
    probar(async |e| {
        let raiz = e.raiz().await;
        let codigo = rol(e, &raiz, "TEMPORAL").await;
        let ruta = format!("{ROLES}/{codigo}");
        exito(
            e,
            Method::DELETE,
            &ruta,
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let bajas = exito(
            e,
            Method::GET,
            &format!("{ROLES}?estado=baja&tam=200"),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        assert!(
            elementos(&bajas)
                .iter()
                .any(|r| r["codigo"] == codigo.as_str())
        );
        exito(
            e,
            Method::POST,
            &format!("{ruta}/reactivar"),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let altas = exito(
            e,
            Method::GET,
            &format!("{ROLES}?estado=alta&tam=200"),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        let nuevo = elementos(&altas)
            .iter()
            .find(|r| r["codigo"] == codigo.as_str())
            .expect("rol reactivado");
        assert_eq!(nuevo["es_sistema"], false);

        for sistema in ["VENTAS", "JEFE_DEPTO", "SUPERADMIN"] {
            let r = e
                .pedir(
                    Method::DELETE,
                    &format!("{ROLES}/{sistema}"),
                    Some(&raiz),
                    None,
                )
                .await;
            problema(&r, StatusCode::CONFLICT, "conflicto", None);
        }
    })
    .await;
}

#[tokio::test]
async fn rf14_los_parametros_validan_su_tipo() {
    // T-IDENT-B05, T-IDENT-D12
    probar(async |e| {
        let raiz = e.raiz().await;
        let lista = exito(e, Method::GET, PARAMETROS, &raiz, None, StatusCode::OK).await;
        let parametro = elementos(&lista)
            .iter()
            .find(|p| p["clave"] == PARAMETRO)
            .expect("parámetro de la papelera");
        assert_eq!(parametro["tipo"], "entero");
        let ruta = format!("{PARAMETROS}/{PARAMETRO}");
        for malo in ["siete", "7,5", ""] {
            let r = e
                .pedir(
                    Method::PATCH,
                    &ruta,
                    Some(&raiz),
                    Some(json!({ "valor": malo })),
                )
                .await;
            problema(
                &r,
                StatusCode::UNPROCESSABLE_ENTITY,
                "validacion",
                Some("valor"),
            );
        }
        let cambiado = exito(
            e,
            Method::PATCH,
            &ruta,
            &raiz,
            Some(json!({ "valor": "9" })),
            StatusCode::OK,
        )
        .await;
        assert_eq!(cambiado["valor"], "9");
        let r = e
            .pedir(
                Method::PATCH,
                &format!("{PARAMETROS}/qa.no_existe"),
                Some(&raiz),
                Some(json!({ "valor": "1" })),
            )
            .await;
        problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
    })
    .await;
}

#[tokio::test]
async fn rf106_la_auditoria_filtra_y_pagina_de_forma_estable() {
    // T-IDENT-B06
    probar(async |e| {
        let raiz = e.raiz().await;
        let sesion_raiz = exito(e, Method::GET, SESION, &raiz, None, StatusCode::OK).await;
        let raiz_id = sesion_raiz["usuario"]["id"]
            .as_str()
            .expect("id")
            .to_string();
        let mut altas = Vec::new();
        for n in 0..3 {
            altas.push(
                e.alta(
                    &raiz,
                    &e.interno(&format!("audit{n}")),
                    "interno",
                    "VENTAS",
                    Some("VENT"),
                )
                .await,
            );
        }
        let hoy = Utc::now().date_naive();
        let filtro = format!(
            "usuario={raiz_id}&accion=alta&entidad=ident_usuario&modulo=ident&departamento=VENT\
             &desde={hoy}&hasta={hoy}"
        );
        let todo = auditoria(e, &raiz, &filtro).await;
        let mut vistos: Vec<String> = elementos(&todo)
            .iter()
            .map(|a| a["entidad_id"].as_str().expect("entidad").to_string())
            .collect();
        vistos.sort();
        let mut esperados = altas.clone();
        esperados.sort();
        assert_eq!(vistos, esperados);
        for a in elementos(&todo) {
            assert_eq!(a["accion"], "alta");
            assert_eq!(a["departamento"], "VENT");
            assert_eq!(a["usuario"]["id"], raiz_id.as_str());
        }

        // Página a página, sin repetir ni perder apuntes.
        let mut paginados = Vec::new();
        for pagina in 1..=3 {
            let p = exito(
                e,
                Method::GET,
                &format!("{AUDITORIA}?tam=1&pagina={pagina}&{filtro}"),
                &raiz,
                None,
                StatusCode::OK,
            )
            .await;
            assert_eq!(p["total"], 3);
            paginados.extend(ids(&p));
        }
        let todos: Vec<String> = ids(&todo);
        assert_eq!(paginados, todos);

        let ayer = hoy - Dias::days(1);
        let vacio = auditoria(e, &raiz, &format!("usuario={raiz_id}&hasta={ayer}")).await;
        assert_eq!(vacio["total"], 0);
        let r = e
            .pedir(
                Method::GET,
                &format!("{AUDITORIA}?accion=borrar"),
                Some(&raiz),
                None,
            )
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("accion"),
        );
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// C. Interfaz entre módulos
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn adr0011_la_interfaz_decide_los_permisos_igual_que_la_api() {
    // T-IDENT-C01
    probar(async |e| {
        let raiz = e.raiz().await;
        let (jefe, token_jefe) = sesion(e, &raiz, "jefe-c01", "JEFE_DEPTO", Some("VENT")).await;
        let (vendedor, token_vendedor) =
            sesion(e, &raiz, "vendedor-c01", "VENTAS", Some("VENT")).await;
        let mut conexion = e.pool.acquire().await.expect("conexión");
        let matriz = ident::interfaz::matriz_vigente(&mut conexion)
            .await
            .expect("matriz");
        for (id, token) in [(&jefe, &token_jefe), (&vendedor, &token_vendedor)] {
            let sujeto = ident::interfaz::sujeto_de_usuario(&mut conexion, id.parse().expect("id"))
                .await
                .expect("sujeto")
                .expect("existe");
            for (departamento, ruta) in [
                ("VENT", format!("{USUARIOS}?departamento=VENT")),
                ("COMP", format!("{USUARIOS}?departamento=COMP")),
            ] {
                let interfaz = matriz.puede(&sujeto, "ident.usuarios_ver", Some(departamento));
                let api = e.pedir(Method::GET, &ruta, Some(token), None).await.status;
                assert_eq!(
                    interfaz,
                    api == StatusCode::OK,
                    "{id} en {departamento}: interfaz {interfaz}, API {api}"
                );
            }
        }
    })
    .await;
}

#[tokio::test]
async fn rf94_otro_modulo_crea_la_cuenta_de_un_cliente_por_la_interfaz() {
    // T-IDENT-C02
    probar(async |e| {
        let raiz = e.raiz().await;
        let sesion_raiz = exito(e, Method::GET, SESION, &raiz, None, StatusCode::OK).await;
        let raiz_id: u64 = sesion_raiz["usuario"]["id"]
            .as_str()
            .expect("id")
            .parse()
            .expect("número");
        let correo = e.interno("cliente-portal");
        let hash = ident::contrasenas::generar_hash(CLAVE_NUEVA).expect("hash");
        let mut tx = e.pool.begin().await.expect("transacción");
        let id = ident::interfaz::crear_cuenta_de_cliente(
            &mut tx,
            &correo.to_uppercase(),
            "QA cliente del portal",
            &hash,
            raiz_id,
        )
        .await
        .expect("cuenta");
        let repetida =
            ident::interfaz::crear_cuenta_de_cliente(&mut tx, &correo, "QA otra", &hash, raiz_id)
                .await;
        assert!(matches!(repetida, Err(nucleo::ErrorNucleo::Conflicto(_))));
        tx.commit().await.expect("confirma");

        let token = e.token(&correo, CLAVE_NUEVA).await;
        let s = exito(e, Method::GET, SESION, &token, None, StatusCode::OK).await;
        assert_eq!(s["usuario"]["id"], id.to_string());
        assert_eq!(s["debe_cambiar_contrasena"], false);
        let roles: Vec<&str> = s["roles"]
            .as_array()
            .expect("roles")
            .iter()
            .map(|r| r["rol"].as_str().expect("rol"))
            .collect();
        assert_eq!(roles, ["CLIENTE"]);
    })
    .await;
}

#[tokio::test]
async fn rf106_un_apunte_en_una_transaccion_deshecha_no_queda() {
    // T-IDENT-C03
    probar(async |e| {
        let raiz = e.raiz().await;
        let sesion_raiz = exito(e, Method::GET, SESION, &raiz, None, StatusCode::OK).await;
        let raiz_id: u64 = sesion_raiz["usuario"]["id"]
            .as_str()
            .expect("id")
            .parse()
            .expect("número");
        let marca = format!("{}c03", e.prefijo);
        for confirmar in [false, true] {
            let mut tx = e.pool.begin().await.expect("transacción");
            nucleo::auditoria::registrar(
                &mut tx,
                &nucleo::auditoria::Apunte::new(
                    "qa",
                    nucleo::auditoria::Accion::Modificacion,
                    "qa_prueba",
                )
                .con_usuario(raiz_id)
                .con_entidad_id(&marca)
                .con_despues(json!({ "confirmada": confirmar })),
            )
            .await
            .expect("apunte");
            if confirmar {
                tx.commit().await.expect("confirma");
            } else {
                tx.rollback().await.expect("deshace");
            }
        }
        let apuntes = auditoria(e, &raiz, &format!("entidad=qa_prueba&entidad_id={marca}")).await;
        assert_eq!(apuntes["total"], 1, "{apuntes}");
        assert_eq!(
            elementos(&apuntes)[0]["valores_despues"]["confirmada"],
            true
        );
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// D. API
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn adr0009_contrasena_mala_y_usuario_inexistente_responden_igual() {
    // T-IDENT-D02
    probar(async |e| {
        let raiz = e.raiz().await;
        let correo = e.interno("existe");
        e.alta(&raiz, &correo, "interno", "VENTAS", Some("VENT"))
            .await;
        e.entrar(&correo).await;
        let mut tiempos = [Duration::ZERO; 2];
        let mut cuerpos = Vec::new();
        for _ in 0..3 {
            for (i, quien) in [correo.clone(), e.interno("no-existe")].iter().enumerate() {
                let inicio = Instant::now();
                let r = e
                    .iniciar(quien, "clave-equivocada-de-qa", "aplicacion")
                    .await;
                tiempos[i] += inicio.elapsed();
                problema(
                    &r,
                    StatusCode::UNAUTHORIZED,
                    "credenciales_no_validas",
                    None,
                );
                cuerpos.push(r.cuerpo);
            }
        }
        assert!(
            cuerpos.windows(2).all(|par| par[0] == par[1]),
            "{cuerpos:?}"
        );
        // El mismo trabajo (Argon2) en los dos casos: ninguno tarda menos de la mitad que el otro.
        let (lento, rapido) = (tiempos[0].max(tiempos[1]), tiempos[0].min(tiempos[1]));
        assert!(lento < rapido * 2, "tiempos: {tiempos:?}");
    })
    .await;
}

#[tokio::test]
async fn adr0009_renovar_alarga_la_sesion_y_un_token_caducado_da_401() {
    // T-IDENT-D04
    probar(async |e| {
        let raiz = e.raiz().await;
        let antes = exito(e, Method::GET, SESION, &raiz, None, StatusCode::OK).await;
        let r = exito(
            e,
            Method::POST,
            &format!("{SESION}/renovar"),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        let nuevo = r["token"].as_str().expect("token nuevo").to_string();
        assert_ne!(nuevo, raiz);
        assert!(
            r["expira_en"].as_str().expect("expira") >= antes["expira_en"].as_str().unwrap_or(""),
            "{r} / {antes}"
        );
        exito(e, Method::GET, SESION, &nuevo, None, StatusCode::OK).await;

        // Caduca: la fecha de fin pasa a ayer en su tabla.
        sqlx::query(
            "UPDATE ident_sesion s JOIN ident_usuario u ON u.id = s.usuario_id \
             SET s.expira_en = ? WHERE u.login LIKE ?",
        )
        .bind(Utc::now() - Dias::days(1))
        .bind(format!("{}%", e.prefijo))
        .execute(&e.pool)
        .await
        .expect("caduca la sesión");
        // La caché de sesiones guarda la validación un momento (ADR-0022).
        ident::cache::invalidar();
        let r = e.pedir(Method::GET, SESION, Some(&nuevo), None).await;
        problema(&r, StatusCode::UNAUTHORIZED, "no_autenticado", None);
        let r = e
            .pedir(
                Method::POST,
                &format!("{SESION}/renovar"),
                Some(&nuevo),
                None,
            )
            .await;
        problema(&r, StatusCode::UNAUTHORIZED, "no_autenticado", None);
    })
    .await;
}

#[tokio::test]
async fn adr0009_cerrar_la_sesion_dos_veces_da_204() {
    // T-IDENT-D05
    probar(async |e| {
        let raiz = e.raiz().await;
        for _ in 0..2 {
            let r = e.pedir(Method::DELETE, SESION, Some(&raiz), None).await;
            assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
        }
        let r = e.pedir(Method::GET, SESION, Some(&raiz), None).await;
        problema(&r, StatusCode::UNAUTHORIZED, "no_autenticado", None);
    })
    .await;
}

#[tokio::test]
async fn rf11_el_listado_combina_filtros_y_pagina() {
    // T-IDENT-D06
    probar(async |e| {
        let raiz = e.raiz().await;
        let a = e
            .alta(
                &raiz,
                &e.interno("lista-a"),
                "interno",
                "VENTAS",
                Some("VENT"),
            )
            .await;
        let b = e
            .alta(
                &raiz,
                &e.interno("lista-b"),
                "interno",
                "VENTAS",
                Some("VENT"),
            )
            .await;
        let c = e
            .alta(
                &raiz,
                &e.interno("lista-c"),
                "interno",
                "COMPRAS",
                Some("COMP"),
            )
            .await;
        exito(
            e,
            Method::DELETE,
            &format!("{USUARIOS}/{b}"),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let buscar = format!("{}lista", e.prefijo);
        let consulta = |filtro: &str| format!("{USUARIOS}?buscar={buscar}&{filtro}");
        let activos_ventas = exito(
            e,
            Method::GET,
            &consulta("estado=activo&departamento=VENT"),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(ids(&activos_ventas), std::slice::from_ref(&a));
        let compras = exito(
            e,
            Method::GET,
            &consulta("departamento=COMP"),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(ids(&compras), std::slice::from_ref(&c));
        let mut paginados = Vec::new();
        for pagina in 1..=3 {
            let p = exito(
                e,
                Method::GET,
                &consulta(&format!("tam=1&pagina={pagina}")),
                &raiz,
                None,
                StatusCode::OK,
            )
            .await;
            assert_eq!(p["total"], 3);
            paginados.extend(ids(&p));
        }
        paginados.sort();
        let mut todos = vec![a, b, c];
        todos.sort();
        assert_eq!(paginados, todos);
        let r = e
            .pedir(Method::GET, &consulta("tam=0"), Some(&raiz), None)
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("tam"),
        );
    })
    .await;
}

#[tokio::test]
async fn rf11_el_listado_filtra_por_rol() {
    // T-IDENT-D06
    probar(async |e| {
        let raiz = e.raiz().await;
        let a = e
            .alta(
                &raiz,
                &e.interno("rol-a"),
                "interno",
                "VENTAS",
                Some("VENT"),
            )
            .await;
        e.alta(
            &raiz,
            &e.interno("rol-b"),
            "interno",
            "ADMINISTRATIVO",
            Some("VENT"),
        )
        .await;
        let buscar = format!("{}rol-", e.prefijo);
        let r = exito(
            e,
            Method::GET,
            &format!("{USUARIOS}?buscar={buscar}&rol=VENTAS"),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(ids(&r), [a]);
    })
    .await;
}

/// Pide un alta con un dato cambiado y devuelve la respuesta.
async fn alta_con(e: &Entorno, token: &str, cambio: (&str, Value)) -> Respuesta {
    let mut cuerpo = json!({
        "correo": e.interno("valida"),
        "nombre_visible": "QA válida",
        "tipo": "interno",
        "rol": "VENTAS",
        "departamento": "VENT",
        "contrasena_inicial": qa_comun::CLAVE_INICIAL,
    });
    cuerpo[cambio.0] = cambio.1;
    e.pedir(Method::POST, USUARIOS, Some(token), Some(cuerpo))
        .await
}

#[tokio::test]
async fn rf11_un_alta_no_valida_da_422_en_castellano() {
    // T-IDENT-D07
    probar(async |e| {
        let raiz = e.raiz().await;
        for (cambio, campo) in [
            (("nombre_visible", json!("   ")), "nombre_visible"),
            (("rol", json!("NO_EXISTE")), "rol"),
        ] {
            let r = alta_con(e, &raiz, cambio).await;
            problema(
                &r,
                StatusCode::UNPROCESSABLE_ENTITY,
                "validacion",
                Some(campo),
            );
        }
        for cambio in [
            ("correo", json!("sin-arroba")),
            ("contrasena_inicial", json!("corta")),
        ] {
            let r = alta_con(e, &raiz, cambio).await;
            problema(&r, StatusCode::UNPROCESSABLE_ENTITY, "validacion", None);
            let detalle = r.cuerpo["detail"].as_str().expect("detalle");
            // En castellano: sin los textos en inglés de serde o de axum.
            for ingles in ["invalid", "expected", "missing", "Failed"] {
                assert!(!detalle.contains(ingles), "{detalle}");
            }
        }
    })
    .await;
}

#[tokio::test]
async fn rf11_un_alta_no_valida_nombra_el_campo_de_la_peticion() {
    // T-IDENT-D07
    probar(async |e| {
        let raiz = e.raiz().await;
        for (cambio, campo) in [
            (("correo", json!("sin-arroba")), "correo"),
            (("contrasena_inicial", json!("corta")), "contrasena_inicial"),
        ] {
            let r = alta_con(e, &raiz, cambio).await;
            problema(
                &r,
                StatusCode::UNPROCESSABLE_ENTITY,
                "validacion",
                Some(campo),
            );
        }
    })
    .await;
}

#[tokio::test]
async fn p10_asignar_y_quitar_roles_con_fecha_de_fin() {
    // T-IDENT-D08
    probar(async |e| {
        let raiz = e.raiz().await;
        let id = e
            .alta(
                &raiz,
                &e.interno("roles"),
                "interno",
                "VENTAS",
                Some("VENT"),
            )
            .await;
        let hasta = (Utc::now().date_naive() + Dias::days(30)).to_string();
        let r = exito(
            e,
            Method::POST,
            &format!("{USUARIOS}/{id}/roles"),
            &raiz,
            Some(json!({ "rol": "COMPRAS", "departamento": "COMP", "hasta": hasta })),
            StatusCode::CREATED,
        )
        .await;
        let asignacion = r["id"].as_str().expect("id").to_string();
        let r = e
            .pedir(
                Method::POST,
                &format!("{USUARIOS}/{id}/roles"),
                Some(&raiz),
                Some(json!({ "rol": "COMPRAS", "departamento": "COMP" })),
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let r = e
            .pedir(
                Method::POST,
                &format!("{USUARIOS}/{id}/roles"),
                Some(&raiz),
                Some(json!({ "rol": "ALMACEN", "departamento": "ALM", "hasta": "31/12/2026" })),
            )
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("hasta"),
        );

        let roles_de = async || {
            let p = exito(
                e,
                Method::GET,
                &format!("{USUARIOS}?buscar={}roles", e.prefijo),
                &raiz,
                None,
                StatusCode::OK,
            )
            .await;
            elementos(&p)[0]["roles"].as_array().expect("roles").clone()
        };
        let roles = roles_de().await;
        let compras = roles
            .iter()
            .find(|r| r["rol"] == "COMPRAS")
            .expect("compras");
        assert_eq!(compras["departamento"], "COMP");
        assert_eq!(compras["hasta"], hasta.as_str());

        exito(
            e,
            Method::DELETE,
            &format!("{USUARIOS}/{id}/roles/{asignacion}"),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        assert!(roles_de().await.iter().all(|r| r["rol"] != "COMPRAS"));
    })
    .await;
}

#[tokio::test]
async fn pi69_restablecer_obliga_a_cambiar_la_contrasena() {
    // T-IDENT-D09
    probar(async |e| {
        let raiz = e.raiz().await;
        let correo = e.interno("olvidadiza");
        let id = e
            .alta(&raiz, &correo, "interno", "VENTAS", Some("VENT"))
            .await;
        let antigua = e.entrar(&correo).await;
        let temporal = "temporal-de-qa-larga";
        exito(
            e,
            Method::POST,
            &format!("{USUARIOS}/{id}/restablecer-contrasena"),
            &raiz,
            Some(json!({ "contrasena_nueva": temporal })),
            StatusCode::NO_CONTENT,
        )
        .await;
        // Sus sesiones se cierran.
        let r = e.pedir(Method::GET, SESION, Some(&antigua), None).await;
        problema(&r, StatusCode::UNAUTHORIZED, "no_autenticado", None);

        let token = e.token(&correo, temporal).await;
        let s = exito(e, Method::GET, SESION, &token, None, StatusCode::OK).await;
        assert_eq!(s["debe_cambiar_contrasena"], true);
        let r = e
            .pedir(Method::GET, "/api/v1/correo/carpetas", Some(&token), None)
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        exito(
            e,
            Method::POST,
            &format!("{SESION}/cambiar-contrasena"),
            &token,
            Some(json!({ "contrasena_actual": temporal, "contrasena_nueva": CLAVE_NUEVA })),
            StatusCode::NO_CONTENT,
        )
        .await;
        let s = exito(e, Method::GET, SESION, &token, None, StatusCode::OK).await;
        assert_eq!(s["debe_cambiar_contrasena"], false);
    })
    .await;
}

#[tokio::test]
async fn rf14_roles_crear_cambiar_listar_y_sus_permisos() {
    // T-IDENT-D10
    probar(async |e| {
        let raiz = e.raiz().await;
        let codigo = rol(e, &raiz, "CRUD").await;
        let r = e
            .pedir(
                Method::POST,
                ROLES,
                Some(&raiz),
                Some(json!({ "codigo": codigo, "nombre": "Repetido" })),
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let r = e
            .pedir(
                Method::POST,
                ROLES,
                Some(&raiz),
                Some(json!({ "codigo": "minusculas", "nombre": "Mal" })),
            )
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("codigo"),
        );
        exito(
            e,
            Method::PATCH,
            &format!("{ROLES}/{codigo}"),
            &raiz,
            Some(json!({ "nombre": "Rol de QA cambiado", "descripcion": "Para las pruebas" })),
            StatusCode::NO_CONTENT,
        )
        .await;
        let lista = exito(
            e,
            Method::GET,
            &format!("{ROLES}?tam=200"),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        let fila = elementos(&lista)
            .iter()
            .find(|r| r["codigo"] == codigo.as_str())
            .expect("rol");
        assert_eq!(fila["nombre"], "Rol de QA cambiado");
        assert_eq!(fila["descripcion"], "Para las pruebas");
        let r = conceder(e, &raiz, &codigo, "catalogo.articulos_ver", "todos").await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let r = conceder(e, &raiz, &codigo, "qa.no_existe", "todos").await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("permiso"),
        );
        let lista = concesiones(e, &raiz, &codigo).await;
        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0]["permiso"], "catalogo.articulos_ver");
        assert_eq!(lista[0]["ambito"], "todos");
    })
    .await;
}

/// Códigos de la matriz de permisos (`docs/requisitos/permisos/matriz-permisos.csv`).
fn permisos_de_la_matriz() -> Vec<String> {
    let csv = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/requisitos/permisos/matriz-permisos.csv"
    ))
    .expect("matriz de permisos");
    let mut codigos: Vec<String> = csv
        .lines()
        .skip(1)
        .filter_map(|l| l.split(';').nth(1))
        .map(str::trim)
        .filter(|c| c.contains('.'))
        .map(str::to_string)
        .collect();
    codigos.sort();
    codigos.dedup();
    codigos
}

#[tokio::test]
async fn rf14_departamentos_y_permisos_son_los_de_la_matriz() {
    // T-IDENT-D11
    probar(async |e| {
        let raiz = e.raiz().await;
        let deps = exito(
            e,
            Method::GET,
            "/api/v1/ident/departamentos?tam=200",
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        let mut codigos: Vec<&str> = elementos(&deps)
            .iter()
            .map(|d| d["codigo"].as_str().expect("código"))
            .collect();
        codigos.sort_unstable();
        for d in ["ADM", "ALM", "COMP", "CONT", "LOG", "VENT"] {
            assert!(codigos.contains(&d), "{codigos:?}");
        }
        let permisos = exito(
            e,
            Method::GET,
            "/api/v1/ident/permisos?tam=200",
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        let mut api: Vec<String> = elementos(&permisos)
            .iter()
            .map(|p| p["codigo"].as_str().expect("código").to_string())
            .collect();
        api.sort();
        let matriz = permisos_de_la_matriz();
        let faltan: Vec<_> = matriz.iter().filter(|p| !api.contains(p)).collect();
        let sobran: Vec<_> = api.iter().filter(|p| !matriz.contains(p)).collect();
        assert!(
            faltan.is_empty() && sobran.is_empty(),
            "faltan {faltan:?}, sobran {sobran:?}"
        );
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// E. Permisos
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn p12_un_jefe_da_altas_solo_en_su_departamento_y_de_empleados() {
    // T-IDENT-E01
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, jefe) = sesion(e, &raiz, "jefe-e01", "JEFE_DEPTO", Some("VENT")).await;
        e.alta(
            &jefe,
            &e.interno("empleado-e01"),
            "interno",
            "VENTAS",
            Some("VENT"),
        )
        .await;
        for (rol, departamento, correo) in [
            ("COMPRAS", "COMP", "otro-dep"),
            ("JEFE_DEPTO", "VENT", "otro-jefe"),
            ("ADMIN", "VENT", "otro-admin"),
        ] {
            let mut cuerpo = json!({
                "correo": e.interno(correo),
                "nombre_visible": "QA no permitida",
                "tipo": "interno",
                "rol": rol,
                "departamento": departamento,
                "contrasena_inicial": qa_comun::CLAVE_INICIAL,
            });
            let r = e
                .pedir(Method::POST, USUARIOS, Some(&jefe), Some(cuerpo.take()))
                .await;
            problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        }
    })
    .await;
}

#[tokio::test]
async fn p12_un_jefe_no_da_bajas() {
    // T-IDENT-E02
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, jefe) = sesion(e, &raiz, "jefe-e02", "JEFE_DEPTO", Some("VENT")).await;
        let empleado = e
            .alta(
                &jefe,
                &e.interno("empleado-e02"),
                "interno",
                "VENTAS",
                Some("VENT"),
            )
            .await;
        let r = e
            .pedir(
                Method::DELETE,
                &format!("{USUARIOS}/{empleado}"),
                Some(&jefe),
                None,
            )
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
    })
    .await;
}

#[tokio::test]
async fn rn17_solo_administracion_concede_permisos() {
    // T-IDENT-E03
    probar(async |e| {
        let raiz = e.raiz().await;
        let codigo = rol(e, &raiz, "E03").await;
        let (_, jefe) = sesion(e, &raiz, "jefe-e03", "JEFE_DEPTO", Some("VENT")).await;
        let (_, admin) = sesion(e, &raiz, "admin-e03", "ADMIN", Some("ADM")).await;
        let r = conceder(e, &jefe, &codigo, "catalogo.articulos_ver", "propio").await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        let r = conceder(e, &admin, &codigo, "catalogo.articulos_ver", "propio").await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    })
    .await;
}

#[tokio::test]
async fn p11_solo_administracion_ve_y_exporta_la_auditoria() {
    // T-IDENT-E05 (cambiada en la hoja del cliente, 21 dic 2026: antes el jefe veía la de su
    // departamento; ahora solo administración, también por la API)
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, admin) = sesion(e, &raiz, "admin-e05", "ADMIN", Some("ADM")).await;
        let (_, jefe) = sesion(e, &raiz, "jefe-e05", "JEFE_DEPTO", Some("VENT")).await;
        let (_, empleado) = sesion(e, &raiz, "empleado-e05", "VENTAS", Some("VENT")).await;
        // Un rol hecho a mano con el permiso concedido sigue sin poder: no es administración.
        let codigo = rol(e, &raiz, "E05").await;
        let r = conceder(e, &raiz, &codigo, "ident.auditoria_ver", "todos").await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let (_, con_permiso) = sesion(e, &raiz, "permiso-e05", &codigo, Some("VENT")).await;

        let pagina = auditoria(e, &admin, "resultado=ok").await;
        assert!(pagina["total"].as_u64().expect("total") >= 1, "{pagina}");
        let r = e
            .pedir(
                Method::GET,
                &format!("{AUDITORIA}/exportar?formato=csv"),
                Some(&admin),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK);
        for token in [&jefe, &empleado, &con_permiso] {
            for ruta in [
                AUDITORIA.to_string(),
                format!("{AUDITORIA}?departamento=VENT"),
                format!("{AUDITORIA}/exportar?formato=pdf"),
            ] {
                let r = e.pedir(Method::GET, &ruta, Some(token), None).await;
                problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
            }
        }
    })
    .await;
}

#[tokio::test]
async fn p21_retirar_un_permiso_surte_efecto_sin_volver_a_entrar() {
    // T-IDENT-E06
    probar(async |e| {
        let raiz = e.raiz().await;
        let codigo = rol(e, &raiz, "E06").await;
        let r = conceder(e, &raiz, &codigo, "ident.usuarios_ver", "todos").await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let concesion = r.cuerpo["id"].as_str().expect("id").to_string();
        let (_, token) = sesion(e, &raiz, "e06", &codigo, Some("VENT")).await;
        exito(e, Method::GET, USUARIOS, &token, None, StatusCode::OK).await;
        exito(
            e,
            Method::DELETE,
            &format!("{ROLES}/{codigo}/permisos/{concesion}"),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let r = e.pedir(Method::GET, USUARIOS, Some(&token), None).await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
    })
    .await;
}

#[tokio::test]
async fn p21_dar_de_baja_invalida_la_sesion_al_instante() {
    // T-IDENT-E07
    probar(async |e| {
        let raiz = e.raiz().await;
        let (id, token) = sesion(e, &raiz, "e07", "VENTAS", Some("VENT")).await;
        exito(e, Method::GET, SESION, &token, None, StatusCode::OK).await;
        exito(
            e,
            Method::DELETE,
            &format!("{USUARIOS}/{id}"),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let r = e.pedir(Method::GET, SESION, Some(&token), None).await;
        problema(&r, StatusCode::UNAUTHORIZED, "no_autenticado", None);
        let r = e
            .iniciar(&e.interno("e07"), CLAVE_NUEVA, "aplicacion")
            .await;
        problema(
            &r,
            StatusCode::UNAUTHORIZED,
            "credenciales_no_validas",
            None,
        );
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// F. Auditoría e integridad
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn rf106_las_sesiones_y_el_bloqueo_quedan_en_la_auditoria() {
    // T-IDENT-F01
    probar(async |e| {
        let raiz = e.raiz().await;
        let correo = e.interno("f01");
        let id = e
            .alta(&raiz, &correo, "interno", "VENTAS", Some("VENT"))
            .await;
        let token = e.entrar(&correo).await;
        exito(
            e,
            Method::DELETE,
            SESION,
            &token,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        for _ in 0..5 {
            let r = e
                .iniciar(&correo, "clave-equivocada-de-qa", "aplicacion")
                .await;
            assert_eq!(r.status, StatusCode::UNAUTHORIZED);
        }
        let apuntes = auditoria(e, &raiz, &format!("usuario={id}")).await;
        let resumen: Vec<(String, String)> = elementos(&apuntes)
            .iter()
            .map(|a| {
                let despues = &a["valores_despues"];
                let detalle = despues["motivo"]
                    .as_str()
                    .or(despues["evento"].as_str())
                    .or(despues["tipo"].as_str())
                    .unwrap_or_default();
                (
                    a["accion"].as_str().unwrap_or_default().to_string(),
                    detalle.to_string(),
                )
            })
            .collect();
        let hay =
            |accion: &str, detalle: &str| resumen.iter().any(|(a, d)| a == accion && d == detalle);
        assert!(hay("inicio_sesion", "aplicacion"), "{resumen:?}");
        // Desde la hoja del cliente (bloque 4), el cierre de sesión tiene su propia acción.
        assert!(hay("cierre_sesion", "cierre_sesion"), "{resumen:?}");
        assert!(hay("fallo_sesion", "clave_incorrecta"), "{resumen:?}");
        assert!(
            hay("fallo_sesion", "clave_incorrecta_y_bloqueo"),
            "{resumen:?}"
        );
    })
    .await;
}

#[tokio::test]
async fn rf106_altas_bajas_roles_y_permisos_quedan_con_antes_y_despues() {
    // T-IDENT-F02
    probar(async |e| {
        let raiz = e.raiz().await;
        let id = e
            .alta(&raiz, &e.interno("f02"), "interno", "VENTAS", Some("VENT"))
            .await;
        exito(
            e,
            Method::PATCH,
            &format!("{USUARIOS}/{id}"),
            &raiz,
            Some(json!({ "nombre_visible": "QA cambiada" })),
            StatusCode::NO_CONTENT,
        )
        .await;
        exito(
            e,
            Method::POST,
            &format!("{USUARIOS}/{id}/roles"),
            &raiz,
            Some(json!({ "rol": "COMPRAS", "departamento": "COMP" })),
            StatusCode::CREATED,
        )
        .await;
        exito(
            e,
            Method::DELETE,
            &format!("{USUARIOS}/{id}"),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let codigo = rol(e, &raiz, "F02").await;
        let r = conceder(e, &raiz, &codigo, "catalogo.articulos_ver", "todos").await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);

        let apuntes = auditoria(e, &raiz, &format!("entidad=ident_usuario&entidad_id={id}")).await;
        let de = |accion: &str| {
            elementos(&apuntes)
                .iter()
                .filter(|a| a["accion"] == accion)
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(de("alta").len(), 1, "{apuntes}");
        assert!(de("alta")[0]["valores_despues"]["rol"] == "VENTAS");
        let cambio = de("modificacion");
        assert!(
            cambio
                .iter()
                .any(|a| a["valores_antes"]["nombre_visible"] == "QA VENTAS"
                    && a["valores_despues"]["nombre_visible"] == "QA cambiada"),
            "{cambio:?}"
        );
        assert_eq!(de("baja").len(), 1, "{apuntes}");
        for a in elementos(&apuntes) {
            assert!(a["usuario"]["id"].as_str().is_some(), "sin autor: {a}");
            assert!(a["momento"].as_str().is_some(), "sin momento: {a}");
        }
        let roles = auditoria(e, &raiz, &format!("accion=permiso&entidad_id={id}")).await;
        let roles_usuario = auditoria(e, &raiz, "entidad=ident_usuario_rol").await;
        assert!(
            roles["total"].as_u64().unwrap_or(0) + roles_usuario["total"].as_u64().unwrap_or(0) > 0,
            "la asignación de rol no deja apunte"
        );
        let permisos = auditoria(e, &raiz, "entidad=ident_rol_permiso").await;
        assert!(
            elementos(&permisos)
                .iter()
                .any(|a| a.to_string().contains(&codigo)),
            "la concesión no deja apunte: {permisos}"
        );
    })
    .await;
}

#[tokio::test]
async fn rnf13_la_auditoria_no_se_modifica_ni_se_borra_por_la_api() {
    // T-IDENT-F03
    probar(async |e| {
        let raiz = e.raiz().await;
        let apuntes = auditoria(e, &raiz, "").await;
        let id = elementos(&apuntes)[0]["id"]
            .as_str()
            .expect("id")
            .to_string();
        for (metodo, ruta) in [
            (Method::PATCH, AUDITORIA.to_string()),
            (Method::DELETE, AUDITORIA.to_string()),
            (Method::POST, AUDITORIA.to_string()),
            (Method::PUT, AUDITORIA.to_string()),
        ] {
            let r = e
                .pedir(
                    metodo.clone(),
                    &ruta,
                    Some(&raiz),
                    Some(json!({ "id": id })),
                )
                .await;
            assert_eq!(r.status, StatusCode::METHOD_NOT_ALLOWED, "{metodo} {ruta}");
        }
        for metodo in [Method::GET, Method::PATCH, Method::DELETE] {
            let r = e
                .pedir(
                    metodo.clone(),
                    &format!("{AUDITORIA}/{id}"),
                    Some(&raiz),
                    None,
                )
                .await;
            assert_eq!(r.status, StatusCode::NOT_FOUND, "{metodo} {AUDITORIA}/{id}");
        }
    })
    .await;
}
