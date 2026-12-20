//! Casos de prueba de recursos humanos contra una MariaDB real (plan de pruebas del bloque de
//! David, `pruebas/modulos/rrhh.md`: RF-04, RF-118, RNF-08, P-05, P-18, PI-98, PI-101).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06) **[PROVISIONAL ·
//! PI-112]**: se comprueba que los datos se protegen, no que su formato sea legalmente
//! suficiente. Las fichas, cuentas y avisos de prueba se borran al empezar y al terminar.
//!
//! Ya cubiertos por `rrhh_real` (recorrido de principio a fin) y por las unitarias de
//! `rrhh::dominio`: A01 (turnos), B01, B03, C03, D01 (DNI), D04, D05, E01 y E03 en parte. Aquí
//! va lo que faltaba.
//!
//! Defectos:
//! - QA-61: quien gestiona ausencias puede aprobar las suyas.
//! - QA-62: dos peticiones de ausencia a la vez para las mismas fechas se guardan las dos.
//!
//! Observación: anular una ausencia aprobada la borra de la tabla (queda en la auditoría con
//! sus datos); el catálogo pedía «se anula, no se borra», pero RF-118 deja el detalle por definir.

mod qa_comun;

use std::panic::{AssertUnwindSafe, resume_unwind};

use axum::http::{Method, StatusCode};
use chrono::{Days, NaiveDate, Utc};
use futures_util::FutureExt;
use qa_comun::{Entorno, Respuesta};
use serde_json::{Value, json};

/// Las pruebas comparten datos: una cada vez.
static TURNO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const EMPLEADOS: &str = "/api/v1/rrhh/empleados";
const AUSENCIAS: &str = "/api/v1/rrhh/ausencias";
const MIS_AUSENCIAS: &str = "/api/v1/rrhh/mi-ficha/ausencias";

async fn limpiar(e: &Entorno) {
    let fichas = format!("{}%@amason.example", e.prefijo);
    for sql in [
        "DELETE a FROM rrhh_ausencia a JOIN rrhh_empleado e ON e.id = a.empleado_id \
         WHERE e.email_corporativo LIKE ?",
        "DELETE h FROM rrhh_horario h JOIN rrhh_empleado e ON e.id = h.empleado_id \
         WHERE e.email_corporativo LIKE ?",
        "DELETE FROM rrhh_empleado WHERE email_corporativo LIKE ?",
        "DELETE a FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
         WHERE u.login LIKE ?",
    ] {
        sqlx::query(sql)
            .bind(&fichas)
            .execute(&e.pool)
            .await
            .expect("limpieza");
    }
    e.limpiar().await;
}

async fn probar(caso: impl AsyncFnOnce(&Entorno)) {
    let _turno = TURNO.lock().await;
    let Some(e) = qa_comun::preparar("rrhhcasos").await else {
        return;
    };
    limpiar(&e).await;
    let resultado = AssertUnwindSafe(caso(&e)).catch_unwind().await;
    limpiar(&e).await;
    if let Err(fallo) = resultado {
        resume_unwind(fallo);
    }
}

fn problema(r: &Respuesta, estado: StatusCode, codigo: &str, campo: Option<&str>) {
    assert_eq!(r.status, estado, "{}", r.cuerpo);
    assert_eq!(r.tipo(), "application/problem+json");
    assert_eq!(r.cuerpo["codigo"], codigo, "{}", r.cuerpo);
    if let Some(campo) = campo {
        assert_eq!(r.cuerpo["campo"], campo, "{}", r.cuerpo);
    }
}

fn hoy() -> NaiveDate {
    Utc::now().date_naive()
}

fn dia(n: u64) -> String {
    (hoy() + Days::new(n)).to_string()
}

/// DNI ficticio con su letra correcta.
fn dni(n: u32) -> String {
    qa_comun::dni(n)
}

/// Ficha ficticia. `n` hace únicos el DNI y el correo corporativo.
fn ficha(e: &Entorno, n: u32, departamento: &str, cuenta: Option<&str>) -> Value {
    json!({
        "nombre": format!("Empleada{n}"),
        "apellidos": "QA Ficticia",
        "documento_identidad": dni(70_000_000 + n),
        "email_corporativo": e.interno(&format!("ficha{n}")),
        "telefono": "600 000 000",
        "direccion": {
            "linea1": format!("Calle QA RRHH {n}"),
            "codigo_postal": "29001",
            "localidad": "Málaga",
            "provincia": "Málaga",
        },
        "departamento": departamento,
        "puesto": "Puesto de prueba",
        "es_repartidor": departamento == "LOG",
        "permiso_conducir": if departamento == "LOG" { Some("B") } else { None },
        "usuario_id": cuenta,
    })
}

/// Cuenta ficticia; devuelve su id y su token.
async fn cuenta(e: &Entorno, raiz: &str, nombre: &str, rol: &str, dpto: &str) -> (String, String) {
    let correo = e.interno(nombre);
    let id = e.alta(raiz, &correo, "interno", rol, Some(dpto)).await;
    (id, e.entrar(&correo).await)
}

/// Da de alta una ficha y devuelve su id.
async fn alta_ficha(e: &Entorno, admin: &str, cuerpo: Value) -> String {
    let r = e
        .pedir(Method::POST, EMPLEADOS, Some(admin), Some(cuerpo))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    r.cuerpo["id"].as_str().expect("id").to_string()
}

async fn pedir_ausencia(e: &Entorno, token: &str, desde: &str, hasta: &str) -> Respuesta {
    e.pedir(
        Method::POST,
        MIS_AUSENCIAS,
        Some(token),
        Some(json!({ "tipo": "vacaciones", "desde": desde, "hasta": hasta })),
    )
    .await
}

/// Una administradora con su ficha enlazada y una repartidora con la suya.
struct Plantilla {
    raiz: String,
    admin: String,
    ficha_admin: String,
    repartidora: String,
    ficha_repartidora: String,
}

async fn plantilla(e: &Entorno) -> Plantilla {
    let raiz = e.raiz().await;
    let (id_admin, admin) = cuenta(e, &raiz, "admin", "ADMIN", "ADM").await;
    let (id_rep, repartidora) = cuenta(e, &raiz, "reparte", "REPARTIDOR", "LOG").await;
    let ficha_admin = alta_ficha(e, &admin, ficha(e, 1, "ADM", Some(&id_admin))).await;
    let ficha_repartidora = alta_ficha(e, &admin, ficha(e, 2, "LOG", Some(&id_rep))).await;
    Plantilla {
        raiz,
        admin,
        ficha_admin,
        repartidora,
        ficha_repartidora,
    }
}

// ---------------------------------------------------------------------------------------------
// A. Ausencias
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn rf118_los_periodos_y_estados_de_las_ausencias() {
    // T-RRHH-A02 y T-RRHH-A03 (por la API)
    probar(async |e| {
        let p = plantilla(e).await;

        // Fin anterior al inicio y fechas pasadas: 422.
        let r = pedir_ausencia(e, &p.repartidora, &dia(10), &dia(9)).await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("hasta"),
        );
        let ayer = (hoy() - Days::new(1)).to_string();
        let r = pedir_ausencia(e, &p.repartidora, &ayer, &dia(1)).await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("desde"),
        );

        // Pedida → rechazada; una rechazada no se aprueba ni bloquea otra petición.
        let r = pedir_ausencia(e, &p.repartidora, &dia(10), &dia(12)).await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let primera = r.cuerpo["id"].as_str().expect("id").to_string();
        let r = e
            .pedir(
                Method::POST,
                &format!("{AUSENCIAS}/{primera}/rechazar"),
                Some(&p.admin),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
        let r = e
            .pedir(
                Method::POST,
                &format!("{AUSENCIAS}/{primera}/aprobar"),
                Some(&p.admin),
                None,
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let r = pedir_ausencia(e, &p.repartidora, &dia(11), &dia(12)).await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let segunda = r.cuerpo["id"].as_str().expect("id").to_string();
        let r = e
            .pedir(
                Method::POST,
                &format!("{AUSENCIAS}/{segunda}/aprobar"),
                Some(&p.admin),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);

        // Administración no puede registrar otra encima de la aprobada.
        let r = e
            .pedir(
                Method::POST,
                AUSENCIAS,
                Some(&p.admin),
                Some(json!({
                    "empleado_id": p.ficha_repartidora,
                    "tipo": "baja_medica",
                    "desde": dia(12),
                    "hasta": dia(13),
                })),
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);

        // Anular la aprobada deja sus datos en la auditoría.
        let r = e
            .pedir(
                Method::DELETE,
                &format!("{AUSENCIAS}/{segunda}"),
                Some(&p.admin),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
        let antes: Option<Value> = sqlx::query_scalar(
            "SELECT valores_antes FROM nucleo_auditoria WHERE modulo = 'rrhh' \
             AND entidad = 'rrhh_ausencia' AND entidad_id = ? AND accion = 'eliminacion'",
        )
        .bind(&segunda)
        .fetch_optional(&e.pool)
        .await
        .expect("auditoría");
        let antes = antes.expect("la anulación queda en la auditoría");
        assert_eq!(antes["estado"], "aprobada", "{antes}");
        assert_eq!(antes["desde"], dia(11), "{antes}");
    })
    .await;
}

#[tokio::test]
#[ignore = "QA-61: quien gestiona ausencias puede aprobar las suyas"]
async fn rf118_nadie_aprueba_sus_propias_ausencias() {
    // T-RRHH-E04
    probar(async |e| {
        let p = plantilla(e).await;
        let r = pedir_ausencia(e, &p.admin, &dia(5), &dia(6)).await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let propia = r.cuerpo["id"].as_str().expect("id").to_string();
        for accion in ["aprobar", "rechazar"] {
            let r = e
                .pedir(
                    Method::POST,
                    &format!("{AUSENCIAS}/{propia}/{accion}"),
                    Some(&p.admin),
                    None,
                )
                .await;
            assert!(
                r.status == StatusCode::FORBIDDEN || r.status == StatusCode::CONFLICT,
                "{accion} la propia: {} {}",
                r.status,
                r.cuerpo
            );
        }
        let estado: String =
            sqlx::query_scalar("SELECT CAST(estado AS CHAR) FROM rrhh_ausencia WHERE id = ?")
                .bind(&propia)
                .fetch_one(&e.pool)
                .await
                .expect("ausencia");
        assert_eq!(estado, "solicitada");
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "QA-62: dos peticiones de ausencia a la vez para las mismas fechas se guardan las dos"]
async fn rf118_dos_peticiones_a_la_vez_no_se_solapan() {
    // T-RRHH-A02 con concurrencia
    probar(async |e| {
        let p = plantilla(e).await;
        for ronda in 0..5u64 {
            let desde = dia(30 + ronda * 10);
            let hasta = dia(32 + ronda * 10);
            let (a, b) = tokio::join!(
                pedir_ausencia(e, &p.repartidora, &desde, &hasta),
                pedir_ausencia(e, &p.repartidora, &desde, &hasta)
            );
            let creadas = [&a, &b]
                .iter()
                .filter(|r| r.status == StatusCode::CREATED)
                .count();
            assert_eq!(
                creadas, 1,
                "ronda {ronda}: {} {} / {} {}",
                a.status, a.cuerpo, b.status, b.cuerpo
            );
        }
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// B. Fichas
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn una_cuenta_no_se_enlaza_a_dos_fichas() {
    // T-RRHH-B02
    probar(async |e| {
        let p = plantilla(e).await;
        let (id_ventas, _) = cuenta(e, &p.raiz, "ventas", "VENTAS", "VENT").await;
        let id_admin: String =
            sqlx::query_scalar("SELECT CAST(usuario_id AS CHAR) FROM rrhh_empleado WHERE id = ?")
                .bind(&p.ficha_admin)
                .fetch_one(&e.pool)
                .await
                .expect("cuenta de la ficha");

        // Alta con una cuenta ya enlazada: 409.
        let r = e
            .pedir(
                Method::POST,
                EMPLEADOS,
                Some(&p.admin),
                Some(ficha(e, 3, "VENT", Some(&id_admin))),
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);

        // Cambiar otra ficha a una cuenta ya enlazada: 409; a una libre, vale.
        let otra = alta_ficha(e, &p.admin, ficha(e, 4, "VENT", None)).await;
        let r = e
            .pedir(
                Method::PATCH,
                &format!("{EMPLEADOS}/{otra}"),
                Some(&p.admin),
                Some(json!({ "usuario_id": id_admin })),
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let r = e
            .pedir(
                Method::PATCH,
                &format!("{EMPLEADOS}/{otra}"),
                Some(&p.admin),
                Some(json!({ "usuario_id": id_ventas })),
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// C. Interfaz entre módulos
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn flota_y_reparto_saben_quien_reparte_y_quien_falta() {
    // T-RRHH-C01 y T-RRHH-C02
    probar(async |e| {
        let p = plantilla(e).await;
        let id: u64 = p.ficha_repartidora.parse().expect("id");
        let admin_id: u64 = p.ficha_admin.parse().expect("id");
        let mut conexion = e.pool.acquire().await.expect("conexión");
        let repartidores = rrhh::interfaz::repartidores_de_alta(&mut conexion)
            .await
            .expect("repartidores");
        let suya = repartidores
            .iter()
            .find(|r| r.id == id)
            .expect("la repartidora está");
        assert!(suya.es_repartidor && suya.de_alta);
        assert_eq!(suya.permiso_conducir.as_deref(), Some("B"));
        assert!(repartidores.iter().all(|r| r.id != admin_id));

        // Pedida (sin aprobar) no cuenta; aprobada sí, solo esos días.
        let r = pedir_ausencia(e, &p.repartidora, &dia(3), &dia(4)).await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let ausencia = r.cuerpo["id"].as_str().expect("id").to_string();
        let ausente = async |c: &mut sqlx::MySqlConnection, n: u64| {
            rrhh::interfaz::esta_ausente(c, id, hoy() + Days::new(n))
                .await
                .expect("ausente")
        };
        assert!(!ausente(&mut conexion, 3).await);
        let r = e
            .pedir(
                Method::POST,
                &format!("{AUSENCIAS}/{ausencia}/aprobar"),
                Some(&p.admin),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
        assert!(!ausente(&mut conexion, 2).await);
        assert!(ausente(&mut conexion, 3).await);
        assert!(ausente(&mut conexion, 4).await);
        assert!(!ausente(&mut conexion, 5).await);

        // De baja, deja de salir entre los repartidores.
        let r = e
            .pedir(
                Method::DELETE,
                &format!("{EMPLEADOS}/{id}?motivo=Prueba"),
                Some(&p.admin),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
        let repartidores = rrhh::interfaz::repartidores_de_alta(&mut conexion)
            .await
            .expect("repartidores");
        assert!(repartidores.iter().all(|r| r.id != id));
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// D. API
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn rf04_filtros_y_paginacion_de_fichas() {
    // T-RRHH-D01
    probar(async |e| {
        let p = plantilla(e).await;
        alta_ficha(e, &p.admin, ficha(e, 5, "VENT", None)).await;
        let buscar = format!("{EMPLEADOS}?buscar=QA%20Ficticia");
        let r = e.pedir(Method::GET, &buscar, Some(&p.admin), None).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["total"], 3, "{}", r.cuerpo);
        let r = e
            .pedir(
                Method::GET,
                &format!("{buscar}&departamento=VENT"),
                Some(&p.admin),
                None,
            )
            .await;
        assert_eq!(r.cuerpo["total"], 1, "{}", r.cuerpo);
        let r = e
            .pedir(
                Method::GET,
                &format!("{buscar}&tam=2&pagina=2"),
                Some(&p.admin),
                None,
            )
            .await;
        assert_eq!(
            r.cuerpo["datos"].as_array().map(Vec::len),
            Some(1),
            "{}",
            r.cuerpo
        );
        let r = e
            .pedir(
                Method::DELETE,
                &format!("{EMPLEADOS}/{}?motivo=Prueba", p.ficha_admin),
                Some(&p.admin),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
        let r = e
            .pedir(
                Method::GET,
                &format!("{buscar}&estado=baja"),
                Some(&p.admin),
                None,
            )
            .await;
        assert_eq!(r.cuerpo["total"], 1, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["datos"][0]["id"], p.ficha_admin.as_str());

        for consulta in ["tam=0", "pagina=0", "departamento=NOEXISTE"] {
            let r = e
                .pedir(
                    Method::GET,
                    &format!("{EMPLEADOS}?{consulta}"),
                    Some(&p.admin),
                    None,
                )
                .await;
            assert_eq!(
                r.status,
                StatusCode::UNPROCESSABLE_ENTITY,
                "{consulta}: {}",
                r.cuerpo
            );
        }
    })
    .await;
}

#[tokio::test]
async fn rf118_mi_ficha_solo_lo_mio() {
    // T-RRHH-D02
    probar(async |e| {
        let p = plantilla(e).await;
        let r = pedir_ausencia(e, &p.admin, &dia(7), &dia(7)).await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let de_admin = r.cuerpo["id"].as_str().expect("id").to_string();
        let r = pedir_ausencia(e, &p.repartidora, &dia(7), &dia(8)).await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let suya = r.cuerpo["id"].as_str().expect("id").to_string();

        // Su ficha y solo sus ausencias.
        let r = e
            .pedir(
                Method::GET,
                "/api/v1/rrhh/mi-ficha",
                Some(&p.repartidora),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["empleado"]["id"], p.ficha_repartidora.as_str());
        let texto = r.cuerpo.to_string();
        assert!(texto.contains(&suya) && !texto.contains(&format!("\"{de_admin}\"")));

        // No retira la de otra persona (404, sin cambios) y sí la suya.
        let r = e
            .pedir(
                Method::DELETE,
                &format!("{MIS_AUSENCIAS}/{de_admin}"),
                Some(&p.repartidora),
                None,
            )
            .await;
        problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
        let r = e
            .pedir(
                Method::DELETE,
                &format!("{MIS_AUSENCIAS}/{suya}"),
                Some(&p.repartidora),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
        let quedan: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM rrhh_ausencia WHERE id IN (?, ?)")
                .bind(&de_admin)
                .bind(&suya)
                .fetch_one(&e.pool)
                .await
                .expect("recuento");
        assert_eq!(quedan, 1, "la de administración sigue");
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// E. Permisos
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn p18_rrhh_no_es_un_departamento() {
    // T-RRHH-E02
    probar(async |e| {
        let raiz = e.raiz().await;
        for dpto in ["RRHH", "RH"] {
            let r = e
                .pedir(
                    Method::POST,
                    "/api/v1/ident/usuarios",
                    Some(&raiz),
                    Some(json!({
                        "correo": e.interno(&format!("jefe-{}", dpto.to_lowercase())),
                        "nombre_visible": "Jefa de QA",
                        "tipo": "interno",
                        "rol": "JEFE_DEPTO",
                        "departamento": dpto,
                        "contrasena_inicial": "Clave-de-prueba-123",
                    })),
                )
                .await;
            assert!(
                r.status == StatusCode::UNPROCESSABLE_ENTITY || r.status == StatusCode::NOT_FOUND,
                "{dpto}: {} {}",
                r.status,
                r.cuerpo
            );
        }
        let existe: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM ident_departamento WHERE codigo IN ('RRHH', 'RH')",
        )
        .fetch_one(&e.pool)
        .await
        .expect("departamentos");
        assert_eq!(existe, 0);
    })
    .await;
}

#[tokio::test]
async fn un_jefe_ve_los_horarios_de_su_departamento_y_no_los_de_otro() {
    // T-RRHH-E03 (lectura) y E01 (documentos)
    probar(async |e| {
        let p = plantilla(e).await;
        let (_, jefe) = cuenta(e, &p.raiz, "jefe", "JEFE_DEPTO", "LOG").await;
        let horario = json!({
            "vigente_desde": dia(1),
            "turnos": [{ "dia_semana": 1, "hora_inicio": "08:00", "hora_fin": "15:00" }],
        });
        for ficha in [&p.ficha_admin, &p.ficha_repartidora] {
            let r = e
                .pedir(
                    Method::PUT,
                    &format!("{EMPLEADOS}/{ficha}/horario"),
                    Some(&p.admin),
                    Some(horario.clone()),
                )
                .await;
            assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
        }
        let r = e
            .pedir(
                Method::GET,
                &format!("{EMPLEADOS}/{}/horario", p.ficha_repartidora),
                Some(&jefe),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        let r = e
            .pedir(
                Method::GET,
                &format!("{EMPLEADOS}/{}/horario", p.ficha_admin),
                Some(&jefe),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
        let r = e
            .pedir(
                Method::GET,
                &format!("/api/v1/rrhh/horarios?departamento=ADM&fecha={}", dia(1)),
                Some(&jefe),
                None,
            )
            .await;
        assert!(
            r.status == StatusCode::FORBIDDEN
                || r.cuerpo["datos"].as_array().is_some_and(Vec::is_empty),
            "{} {}",
            r.status,
            r.cuerpo
        );
        // Los documentos de RR. HH. de su departamento tampoco (permiso sensible, P-05).
        let r = e
            .pedir(
                Method::GET,
                &format!("{EMPLEADOS}/{}/documentos", p.ficha_repartidora),
                Some(&jefe),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// F. Auditoría e integridad
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn p05_consultar_ausencias_queda_en_la_auditoria() {
    // T-RRHH-F01
    probar(async |e| {
        let p = plantilla(e).await;
        let cuantas = async || -> i64 {
            sqlx::query_scalar(
                "SELECT COUNT(*) FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
                 WHERE a.modulo = 'rrhh' AND a.accion = 'consulta' AND u.login LIKE ?",
            )
            .bind(format!("{}admin%", e.prefijo))
            .fetch_one(&e.pool)
            .await
            .expect("auditoría")
        };
        let antes = cuantas().await;
        let r = e
            .pedir(
                Method::GET,
                &format!("{AUSENCIAS}?empleado_id={}", p.ficha_repartidora),
                Some(&p.admin),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        assert_eq!(cuantas().await, antes + 1, "la consulta de ausencias");
        let r = e
            .pedir(
                Method::GET,
                &format!("{EMPLEADOS}/{}", p.ficha_repartidora),
                Some(&p.admin),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        assert_eq!(cuantas().await, antes + 2, "la consulta de la ficha");
    })
    .await;
}

#[tokio::test]
async fn rnf08_dar_de_baja_no_borra_horarios_ni_ausencias() {
    // T-RRHH-F02
    probar(async |e| {
        let p = plantilla(e).await;
        let r = e
            .pedir(
                Method::PUT,
                &format!("{EMPLEADOS}/{}/horario", p.ficha_repartidora),
                Some(&p.admin),
                Some(json!({
                    "vigente_desde": dia(0),
                    "turnos": [{ "dia_semana": 2, "hora_inicio": "09:00", "hora_fin": "14:00" }],
                })),
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
        let r = pedir_ausencia(e, &p.repartidora, &dia(15), &dia(16)).await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);

        let filas = async || -> (i64, i64) {
            sqlx::query_as(
                "SELECT (SELECT COUNT(*) FROM rrhh_horario WHERE empleado_id = ?), \
                        (SELECT COUNT(*) FROM rrhh_ausencia WHERE empleado_id = ?)",
            )
            .bind(&p.ficha_repartidora)
            .bind(&p.ficha_repartidora)
            .fetch_one(&e.pool)
            .await
            .expect("recuento")
        };
        let antes = filas().await;
        assert_eq!(antes, (1, 1));
        let r = e
            .pedir(
                Method::DELETE,
                &format!("{EMPLEADOS}/{}?motivo=Prueba", p.ficha_repartidora),
                Some(&p.admin),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
        assert_eq!(filas().await, antes);
        let r = e
            .pedir(
                Method::POST,
                &format!("{EMPLEADOS}/{}/reactivar", p.ficha_repartidora),
                Some(&p.admin),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
        assert_eq!(filas().await, antes);
    })
    .await;
}
