//! QA · Integridad de los datos y de la auditoría, contra una MariaDB real.
//!
//! Comprueba que no se pierde información (RNF-08): migraciones repetibles, baja y reactivación
//! sin pérdida, eliminación definitiva sin errores internos ni pérdida de auditoría, y operaciones
//! compuestas que no dejan datos a medias. También que la auditoría registra las operaciones
//! sensibles y no se puede tocar desde la API (RF-106, RNF-13, PI-94).
//! Requisitos: RNF-08, RNF-13, RF-106, PI-93, PI-94 y PI-98.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`.

mod qa_comun;

use axum::http::{Method, StatusCode};
use nucleo::bd;
use nucleo::registro::RegistroModulos;
use qa_comun::{CLAVE_NUEVA, Entorno, MODULOS, dni, preparar};
use serde_json::{Value, json};

/// Último apunte de auditoría: (id, usuario, acción, entidad, entidad_id, resultado).
type Apunte = (u64, Option<u64>, String, String, Option<String>, String);

async fn apuntes_desde(e: &Entorno, desde: u64) -> Vec<Apunte> {
    sqlx::query_as(
        "SELECT id, usuario_id, CAST(accion AS CHAR), entidad, entidad_id, CAST(resultado AS CHAR) \
         FROM nucleo_auditoria WHERE id > ? ORDER BY id",
    )
    .bind(desde)
    .fetch_all(&e.pool)
    .await
    .expect("auditoría")
}

async fn ultimo_apunte(e: &Entorno) -> u64 {
    let (id,): (Option<u64>,) = sqlx::query_as("SELECT MAX(id) FROM nucleo_auditoria")
        .fetch_one(&e.pool)
        .await
        .expect("max");
    id.unwrap_or(0)
}

async fn id_usuario(e: &Entorno, login: &str) -> u64 {
    let (id,): (u64,) = sqlx::query_as("SELECT id FROM ident_usuario WHERE login = ?")
        .bind(login)
        .fetch_one(&e.pool)
        .await
        .expect("usuario");
    id
}

/// Quita de una ficha los campos que cambian legítimamente con una baja y una reactivación.
fn sin_estado(mut ficha: Value) -> Value {
    if let Some(o) = ficha.as_object_mut() {
        o.retain(|k, _| {
            !matches!(
                k.as_str(),
                "estado" | "fecha_baja" | "motivo_baja" | "actualizado_en"
            )
        });
    }
    ficha
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_se_pierde_informacion_y_la_auditoria_se_conserva() {
    let Some(e) = preparar("integridad").await else {
        return;
    };
    let raiz = e.raiz().await;
    let id_raiz = id_usuario(&e, &e.interno("root")).await;

    // --- 1. Aplicar las migraciones otra vez no falla ni duplica la siembra.
    let contar = |consulta: &'static str| {
        let pool = e.pool.clone();
        async move {
            let (n,): (i64,) = sqlx::query_as(consulta)
                .fetch_one(&pool)
                .await
                .expect("contar");
            n
        }
    };
    let antes = (
        contar("SELECT COUNT(*) FROM ident_permiso").await,
        contar("SELECT COUNT(*) FROM ident_rol_permiso").await,
        contar("SELECT COUNT(*) FROM ident_departamento").await,
        contar("SELECT COUNT(*) FROM nucleo_parametro").await,
    );
    let mut registro = RegistroModulos::new();
    registro.registrar(ident::ModuloIdent).expect("ident");
    registro.registrar(docs::ModuloDocs).expect("docs");
    registro
        .registrar(terceros::ModuloTerceros)
        .expect("terceros");
    registro.registrar(puntos::ModuloPuntos).expect("puntos");
    registro.registrar(correo::ModuloCorreo).expect("correo");
    registro.registrar(notif::ModuloNotif).expect("notif");
    registro
        .registrar(catalogo::ModuloCatalogo)
        .expect("catalogo");
    registro.registrar(pedidos::ModuloPedidos).expect("pedidos");
    registro.registrar(almacen::ModuloAlmacen).expect("almacen");
    registro.registrar(envios::ModuloEnvios).expect("envios");
    registro
        .registrar(marketplace::ModuloMarketplace)
        .expect("marketplace");
    registro.registrar(rrhh::ModuloRrhh).expect("rrhh");
    registro.registrar(flota::ModuloFlota).expect("flota");
    registro
        .registrar(facturacion::ModuloFacturacion)
        .expect("facturacion");
    registro.registrar(reparto::ModuloReparto).expect("reparto");
    registro.registrar(compras::ModuloCompras).expect("compras");
    let activos = registro
        .resolver(&MODULOS.map(str::to_string))
        .expect("resuelve");
    bd::migrar(&e.pool, &activos)
        .await
        .expect("segunda migración");
    bd::migrar(&e.pool, &activos)
        .await
        .expect("tercera migración");
    let despues = (
        contar("SELECT COUNT(*) FROM ident_permiso").await,
        contar("SELECT COUNT(*) FROM ident_rol_permiso").await,
        contar("SELECT COUNT(*) FROM ident_departamento").await,
        contar("SELECT COUNT(*) FROM nucleo_parametro").await,
    );
    assert_eq!(antes, despues, "repetir las migraciones cambia la siembra");

    // --- 2. Baja y reactivación de un cliente conservan toda la ficha (RNF-08, PI-98).
    let cliente = e.cliente(&raiz, "Cliente Integridad", 11).await;
    let ficha = format!("/api/v1/terceros/clientes/{cliente}");
    let r = e
        .pedir(
            Method::PATCH,
            &ficha,
            Some(&raiz),
            Some(json!({ "telefono": "910001111", "nombre": "Cliente Íntegro" })),
        )
        .await;
    assert!(
        r.status.is_success(),
        "modificar cliente: {} {}",
        r.status,
        r.cuerpo
    );
    let original = e.pedir(Method::GET, &ficha, Some(&raiz), None).await.cuerpo;
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{ficha}?motivo=Prueba%20de%20QA"),
            Some(&raiz),
            None,
        )
        .await;
    assert!(
        r.status.is_success(),
        "baja de cliente: {} {}",
        r.status,
        r.cuerpo
    );
    let de_baja = e.pedir(Method::GET, &ficha, Some(&raiz), None).await;
    assert_eq!(
        de_baja.status,
        StatusCode::OK,
        "la ficha de baja no se puede consultar"
    );
    assert_eq!(
        sin_estado(de_baja.cuerpo),
        sin_estado(original.clone()),
        "la baja cambió la ficha"
    );
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/reactivar"),
            Some(&raiz),
            None,
        )
        .await;
    assert!(
        r.status.is_success(),
        "reactivar cliente: {} {}",
        r.status,
        r.cuerpo
    );
    let reactivado = e.pedir(Method::GET, &ficha, Some(&raiz), None).await.cuerpo;
    assert_eq!(
        sin_estado(reactivado),
        sin_estado(original),
        "reactivar no devolvió la ficha"
    );

    // --- 3. Baja y reactivación de un usuario conservan sus roles (P-21).
    let eva = e.interno("eva");
    let id_eva = e.alta(&raiz, &eva, "interno", "VENTAS", Some("VENT")).await;
    let t_eva = e.entrar(&eva).await;
    let roles = || async {
        let r = e
            .pedir(
                Method::GET,
                &format!("/api/v1/ident/usuarios?buscar={eva}&estado=activo"),
                Some(&raiz),
                None,
            )
            .await;
        r.cuerpo["datos"][0]["roles"].clone()
    };
    let roles_antes = roles().await;
    assert!(
        roles_antes.as_array().is_some_and(|a| !a.is_empty()),
        "sin roles: {roles_antes}"
    );
    let usuario = format!("/api/v1/ident/usuarios/{id_eva}");
    let r = e.pedir(Method::DELETE, &usuario, Some(&raiz), None).await;
    assert!(
        r.status.is_success(),
        "baja de usuario: {} {}",
        r.status,
        r.cuerpo
    );
    let r = e
        .pedir(
            Method::POST,
            &format!("{usuario}/reactivar"),
            Some(&raiz),
            None,
        )
        .await;
    assert!(
        r.status.is_success(),
        "reactivar usuario: {} {}",
        r.status,
        r.cuerpo
    );
    assert_eq!(roles().await, roles_antes, "la reactivación perdió roles");
    let t_eva = {
        let _ = t_eva;
        e.token(&eva, CLAVE_NUEVA).await
    };

    // --- 4. Eliminar definitivamente a un usuario con buzón y correo: 204 o 409, nunca 500, y
    //        su auditoría se conserva (RNF-13).
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/correo/mensajes",
            Some(&t_eva),
            Some(json!({ "para": [e.interno("root")], "asunto": "Antes de irme", "cuerpo": "Adiós" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let id_eva_num = id_usuario(&e, &eva).await;
    let (apuntes_eva,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM nucleo_auditoria WHERE usuario_id = ?")
            .bind(id_eva_num)
            .fetch_one(&e.pool)
            .await
            .expect("contar");
    assert!(apuntes_eva > 0);
    let r = e.pedir(Method::DELETE, &usuario, Some(&raiz), None).await;
    assert!(r.status.is_success());
    let r = e
        .pedir(
            Method::POST,
            &format!("{usuario}/eliminar"),
            Some(&raiz),
            None,
        )
        .await;
    assert!(
        matches!(r.status, StatusCode::NO_CONTENT | StatusCode::CONFLICT),
        "eliminar usuario con buzón: {} {}",
        r.status,
        r.cuerpo
    );
    assert!(r.status != StatusCode::CONFLICT || r.tipo() == "application/problem+json");
    let (apuntes_eva_despues,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM nucleo_auditoria WHERE usuario_id = ?")
            .bind(id_eva_num)
            .fetch_one(&e.pool)
            .await
            .expect("contar");
    assert!(
        apuntes_eva_despues >= apuntes_eva,
        "eliminar al usuario borró su auditoría"
    );
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/correo/mensajes?buscar=Antes%20de%20irme",
            Some(&raiz),
            None,
        )
        .await;
    assert_eq!(
        r.cuerpo["total"], 1,
        "el destinatario perdió el correo: {}",
        r.cuerpo
    );

    // --- 5. Las operaciones sensibles dejan apunte, con quién y resultado (RF-106, PI-94).
    let ventas = e.interno("ventas");
    let desde = ultimo_apunte(&e).await;
    let id_ventas = e
        .alta(&raiz, &ventas, "interno", "VENTAS", Some("VENT"))
        .await;
    let t_ventas = e.entrar(&ventas).await;
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/ident/usuarios",
            Some(&t_ventas),
            Some(json!({
                "correo": e.interno("denegado"),
                "nombre_visible": "Denegado",
                "tipo": "interno",
                "rol": "VENTAS",
                "departamento": "VENT",
                "contrasena_inicial": qa_comun::CLAVE_INICIAL,
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/ident/usuarios/{id_ventas}/restablecer-contrasena"),
            Some(&raiz),
            Some(json!({ "contrasena_nueva": "restablecida-por-qa" })),
        )
        .await;
    assert!(
        r.status.is_success(),
        "restablecer: {} {}",
        r.status,
        r.cuerpo
    );
    // Restablecer la contraseña cierra las sesiones del usuario (ADR-0009).
    let r = e
        .pedir(Method::GET, "/api/v1/ident/sesion", Some(&t_ventas), None)
        .await;
    assert_eq!(
        r.status,
        StatusCode::UNAUTHORIZED,
        "restablecer no cierra sus sesiones"
    );
    let apuntes = apuntes_desde(&e, desde).await;
    let hay = |usuario: u64, accion: &str, resultado: &str| {
        apuntes
            .iter()
            .any(|(_, u, a, _, _, r)| *u == Some(usuario) && a == accion && r == resultado)
    };
    let id_ventas_num = id_usuario(&e, &ventas).await;
    assert!(
        hay(id_raiz, "alta", "ok"),
        "el alta no queda en la auditoría: {apuntes:?}"
    );
    assert!(
        hay(id_raiz, "modificacion", "ok"),
        "restablecer la contraseña no queda: {apuntes:?}"
    );
    assert!(
        hay(id_ventas_num, "alta", "denegado"),
        "el alta denegada no queda: {apuntes:?}"
    );
    for (_, _, _, entidad, _, _) in &apuntes {
        assert!(!entidad.is_empty());
    }
    let texto: Vec<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT valores_antes, valores_despues FROM nucleo_auditoria WHERE id > ?")
            .bind(desde)
            .fetch_all(&e.pool)
            .await
            .expect("valores");
    for (antes, despues) in texto {
        for v in [antes, despues].into_iter().flatten() {
            assert!(
                !v.contains("restablecida-por-qa") && !v.contains(qa_comun::CLAVE_INICIAL),
                "la auditoría guarda una contraseña en claro: {v}"
            );
        }
    }

    // --- 6. La auditoría no se puede crear, cambiar ni borrar desde la API (RNF-13).
    let contrato = qa_comun::contrato();
    for (ruta, operaciones) in contrato["paths"].as_object().expect("paths") {
        if ruta.contains("auditoria") {
            let metodos: Vec<&String> = operaciones.as_object().expect("ops").keys().collect();
            assert_eq!(metodos, vec!["get"], "{ruta} admite {metodos:?}");
        }
    }
    for metodo in [Method::POST, Method::PUT, Method::PATCH, Method::DELETE] {
        for ruta in ["/api/v1/ident/auditoria", "/api/v1/ident/auditoria/1"] {
            let r = e
                .pedir(metodo.clone(), ruta, Some(&raiz), Some(json!({})))
                .await;
            assert!(
                !r.status.is_success(),
                "{metodo} {ruta} responde {} con la auditoría",
                r.status
            );
        }
    }

    // --- 7. Una operación compuesta que falla no deja datos a medias: aceptar una solicitud
    //        con un documento fiscal ya usado deja la solicitud pendiente y no crea a nadie.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/correo/entrada",
            None,
            Some(json!({ "nombre": "Duplicada QA", "email": e.externo("duplicada"), "para": e.interno("root"), "cuerpo": "Hola" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    let lista = e
        .pedir(
            Method::GET,
            &format!("/api/v1/terceros/solicitudes?buscar={}duplicada", e.prefijo),
            Some(&raiz),
            None,
        )
        .await;
    let solicitud = lista.cuerpo["datos"][0]["id"]
        .as_str()
        .expect("solicitud")
        .to_string();
    let clientes_antes = contar("SELECT COUNT(*) FROM terceros_cliente").await;
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/terceros/solicitudes/{solicitud}/aprobar"),
            Some(&raiz),
            Some(json!({
                "tipo": "cliente",
                "documento_fiscal": dni(70_000_011),
                "direccion": {
                    "linea1": "Calle QA duplicada",
                    "codigo_postal": "28001",
                    "localidad": "Madrid",
                    "provincia": "Madrid",
                },
            })),
        )
        .await;
    assert!(
        matches!(
            r.status,
            StatusCode::CONFLICT | StatusCode::UNPROCESSABLE_ENTITY
        ),
        "aceptar con un documento repetido: {} {}",
        r.status,
        r.cuerpo
    );
    assert_eq!(
        contar("SELECT COUNT(*) FROM terceros_cliente").await,
        clientes_antes,
        "quedó un cliente a medias"
    );
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/terceros/solicitudes/{solicitud}"),
            Some(&raiz),
            None,
        )
        .await;
    assert_eq!(
        r.cuerpo["estado"], "pendiente",
        "la solicitud cambió de estado: {}",
        r.cuerpo
    );

    e.limpiar().await;
}
