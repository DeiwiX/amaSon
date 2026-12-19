//! Casos del plan de pruebas de `flota` contra una MariaDB real (bloque de Kenneth, T-FLO-C03,
//! D01, D07, E06 y F02): capacidad positiva tras redondear (PI-25), asignación vigente con
//! asignaciones futuras (RF-36), identificadores del cuerpo (ADR-0010), escrituras denegadas que
//! no revelan si el registro existe (RNF-05) y auditoría de las próximas fechas (RF-106, RF-137).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); todo se borra al
//! empezar y al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use chrono::{Days, Duration, SecondsFormat, Utc};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};
use tokio::sync::Mutex;

/// Las pruebas comparten superadministrador y matrículas: van de una en una.
static TURNO: Mutex<()> = Mutex::const_new(());

const FLOTA: &str = "/api/v1/flota";
const MATRICULA: &str = "PRBQA";

async fn limpiar(e: &Entorno) {
    let matricula = format!("{MATRICULA}%");
    let empleados = format!("{}%", e.prefijo);
    for (sql, patron) in [
        (
            "DELETE a FROM flota_asignacion a JOIN flota_vehiculo v ON v.id = a.vehiculo_id \
             WHERE v.matricula LIKE ?",
            matricula.as_str(),
        ),
        (
            "DELETE m FROM flota_mantenimiento m JOIN flota_vehiculo v ON v.id = m.vehiculo_id \
             WHERE v.matricula LIKE ?",
            matricula.as_str(),
        ),
        (
            "DELETE FROM flota_vehiculo WHERE matricula LIKE ?",
            matricula.as_str(),
        ),
        (
            "DELETE FROM rrhh_empleado WHERE email_corporativo LIKE ?",
            empleados.as_str(),
        ),
        (
            "DELETE FROM terceros_direccion WHERE linea1 LIKE ?",
            "Calle Flota QA%",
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

fn id(r: &Value) -> String {
    r["id"].as_str().expect("id").to_string()
}

/// Logística (para dar de alta) y un repartidor con su ficha enlazada a la cuenta.
async fn logistica_y_repartidor(e: &Entorno) -> (String, String, String) {
    let raiz = e.raiz().await;
    e.alta(&raiz, &e.interno("admin"), "interno", "ADMIN", Some("ADM"))
        .await;
    e.alta(
        &raiz,
        &e.interno("log"),
        "interno",
        "LOGISTICA",
        Some("LOG"),
    )
    .await;
    let cuenta = e
        .alta(
            &raiz,
            &e.interno("reparte"),
            "interno",
            "REPARTIDOR",
            Some("LOG"),
        )
        .await;
    let admin = e.entrar(&e.interno("admin")).await;
    let log = e.entrar(&e.interno("log")).await;
    let reparte = e.entrar(&e.interno("reparte")).await;
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/rrhh/empleados",
            Some(&admin),
            Some(json!({
                "nombre": "Sergio",
                "apellidos": "Prueba Ficticia",
                "documento_identidad": qa_comun::dni(61_234_567),
                "email_corporativo": e.interno("ficha-sergio"),
                "telefono": "600 123 456",
                "direccion": {
                    "linea1": "Calle Flota QA 1",
                    "codigo_postal": "29001",
                    "localidad": "Málaga",
                    "provincia": "Málaga",
                },
                "departamento": "LOG",
                "es_repartidor": true,
                "permiso_conducir": "B",
                "usuario_id": cuenta,
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    (log, reparte, id(&r.cuerpo))
}

async fn vehiculo(e: &Entorno, token: &str, sufijo: &str) -> String {
    let r = e
        .pedir(
            Method::POST,
            &format!("{FLOTA}/vehiculos"),
            Some(token),
            Some(json!({ "matricula": format!("{MATRICULA}{sufijo}") })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    id(&r.cuerpo)
}

fn instante(t: chrono::DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

// T-FLO-D01 · QA-42 · RF-35, PI-25: una carga que se redondea a cero es un dato no válido (422
// en su campo), no un error de la base de datos.
#[tokio::test]
#[ignore = "QA-42: una carga de 0,004 kg pasa la validación y llega como 0 a la base de datos"]
async fn pi25_una_carga_que_redondea_a_cero_da_422() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("flota-casos").await else {
        return;
    };
    limpiar(&e).await;
    let (log, _, _) = logistica_y_repartidor(&e).await;
    let r = e
        .pedir(
            Method::POST,
            &format!("{FLOTA}/vehiculos"),
            Some(&log),
            Some(json!({ "matricula": format!("{MATRICULA}1"), "carga_max_kg": 0.004 })),
        )
        .await;
    limpiar(&e).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "carga_max_kg");
}

// T-FLO-C03 · QA-43 · RF-36, PI-26: las asignaciones futuras no ocultan el vehículo vigente.
#[tokio::test]
#[ignore = "QA-43: con 5 asignaciones futuras (20 en «Mi vehículo») desaparece la vigente"]
async fn rf36_las_asignaciones_futuras_no_ocultan_el_vehiculo_vigente() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("flota-casos").await else {
        return;
    };
    limpiar(&e).await;
    let (log, reparte, sergio) = logistica_y_repartidor(&e).await;
    let furgo = vehiculo(&e, &log, "2").await;
    let ahora = Utc::now();
    let asignaciones = format!("{FLOTA}/asignaciones");
    let mut tramos = vec![(ahora - Duration::hours(1), ahora + Duration::hours(1))];
    for d in 1..=20u64 {
        let desde = ahora + Days::new(d);
        tramos.push((desde, desde + Duration::hours(1)));
    }
    for (desde, hasta) in &tramos {
        let r = e
            .pedir(
                Method::POST,
                &asignaciones,
                Some(&log),
                Some(json!({
                    "vehiculo_id": furgo,
                    "empleado_id": sergio,
                    "desde": instante(*desde),
                    "hasta": instante(*hasta),
                })),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    }
    let repartidores = e
        .pedir(
            Method::GET,
            &format!("{FLOTA}/repartidores"),
            Some(&log),
            None,
        )
        .await;
    let mio = e
        .pedir(
            Method::GET,
            &format!("{FLOTA}/mi-vehiculo"),
            Some(&reparte),
            None,
        )
        .await;
    limpiar(&e).await;
    assert_eq!(
        repartidores.status,
        StatusCode::OK,
        "{}",
        repartidores.cuerpo
    );
    let fila = repartidores
        .cuerpo
        .as_array()
        .expect("lista")
        .iter()
        .find(|r| r["empleado_id"] == sergio.as_str())
        .cloned()
        .expect("el repartidor de la prueba");
    assert_eq!(mio.status, StatusCode::OK, "{}", mio.cuerpo);
    assert_eq!(
        fila["vehiculo_actual"],
        format!("{MATRICULA}2"),
        "selector de repartidores"
    );
    assert_eq!(mio.cuerpo["vehiculo"]["id"], furgo.as_str(), "Mi vehículo");
}

// T-FLO-D07 · QA-44 · RF-36, RF-137, ADR-0010: un identificador no numérico en el cuerpo es un
// dato no válido (422 en su campo); uno numérico que no existe, 404.
#[tokio::test]
#[ignore = "QA-44: vehiculo_id no numérico en el cuerpo da 404 en vez de 422 con su campo"]
async fn rf36_un_identificador_invalido_en_el_cuerpo_senala_su_campo() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("flota-casos").await else {
        return;
    };
    limpiar(&e).await;
    let (log, _, sergio) = logistica_y_repartidor(&e).await;
    let asignacion = |v: &str| json!({ "vehiculo_id": v, "empleado_id": sergio });
    let hoy = Utc::now().date_naive().to_string();
    let mantenimiento = |v: &str| json!({ "vehiculo_id": v, "tipo": "averia", "entrada": hoy });
    let mut r = Vec::new();
    for (ruta, cuerpo) in [
        ("asignaciones", asignacion("abc")),
        ("asignaciones", asignacion("999999999")),
        ("mantenimientos", mantenimiento("abc")),
        ("mantenimientos", mantenimiento("999999999")),
    ] {
        r.push(
            e.pedir(
                Method::POST,
                &format!("{FLOTA}/{ruta}"),
                Some(&log),
                Some(cuerpo),
            )
            .await,
        );
    }
    let empleado_malo = e
        .pedir(
            Method::POST,
            &format!("{FLOTA}/asignaciones"),
            Some(&log),
            Some(json!({ "vehiculo_id": "1", "empleado_id": "abc" })),
        )
        .await;
    limpiar(&e).await;
    assert_eq!(
        empleado_malo.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "control"
    );
    assert_eq!(empleado_malo.cuerpo["campo"], "empleado_id");
    assert_eq!(r[1].status, StatusCode::NOT_FOUND, "{}", r[1].cuerpo);
    assert_eq!(r[3].status, StatusCode::NOT_FOUND, "{}", r[3].cuerpo);
    for malo in [&r[0], &r[2]] {
        assert_eq!(
            malo.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            malo.cuerpo
        );
        assert_eq!(malo.cuerpo["campo"], "vehiculo_id");
    }
}

// T-FLO-E06 · QA-45 · RF-16, RNF-05, PI-67: sin permisos de flota, escribir sobre un registro que
// existe y sobre uno que no existe recibe la misma respuesta.
#[tokio::test]
#[ignore = "QA-45: sin permiso, un vehículo que existe da 403 y uno que no existe da 404"]
async fn rnf05_una_escritura_denegada_no_revela_si_existe_el_registro() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("flota-casos").await else {
        return;
    };
    limpiar(&e).await;
    let (log, _, _) = logistica_y_repartidor(&e).await;
    let raiz = e.token(&e.interno("root"), qa_comun::CLAVE_NUEVA).await;
    e.alta(
        &raiz,
        &e.interno("ventas"),
        "interno",
        "VENTAS",
        Some("VENT"),
    )
    .await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let furgo = vehiculo(&e, &log, "3").await;
    let cambio = json!({ "marca": "Otra" });
    let mut pares = Vec::new();
    for (metodo, plantilla, cuerpo) in [
        (Method::PATCH, "vehiculos/{}", Some(cambio.clone())),
        (Method::DELETE, "vehiculos/{}?motivo=Prueba", None),
        (Method::POST, "vehiculos/{}/eliminar", None),
    ] {
        let existe = e
            .pedir(
                metodo.clone(),
                &format!("{FLOTA}/{}", plantilla.replace("{}", &furgo)),
                Some(&ventas),
                cuerpo.clone(),
            )
            .await;
        let no_existe = e
            .pedir(
                metodo,
                &format!("{FLOTA}/{}", plantilla.replace("{}", "999999999")),
                Some(&ventas),
                cuerpo,
            )
            .await;
        pares.push((plantilla, existe.status, no_existe.status));
    }
    // Control: asignar comprueba el permiso antes de buscar el vehículo.
    let asignar = e
        .pedir(
            Method::POST,
            &format!("{FLOTA}/asignaciones"),
            Some(&ventas),
            Some(json!({ "vehiculo_id": "999999999", "empleado_id": "1" })),
        )
        .await;
    limpiar(&e).await;
    assert_eq!(asignar.status, StatusCode::FORBIDDEN, "{}", asignar.cuerpo);
    for (ruta, existe, no_existe) in pares {
        assert_eq!(
            existe,
            StatusCode::FORBIDDEN,
            "{ruta} con un vehículo que existe"
        );
        assert_eq!(existe, no_existe, "{ruta}: la respuesta delata si existe");
    }
}

// T-FLO-F02 · QA-46 · RF-106, RF-137, RNF-08: el apunte de auditoría permite reconstruir la
// fecha de ITV anterior y la nueva.
#[tokio::test]
#[ignore = "QA-46: al cambiar la próxima ITV, la auditoría guarda la nueva pero no la anterior"]
async fn rf106_la_auditoria_identifica_el_cambio_de_fecha_de_itv() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("flota-casos").await else {
        return;
    };
    limpiar(&e).await;
    let (log, _, _) = logistica_y_repartidor(&e).await;
    let furgo = vehiculo(&e, &log, "4").await;
    let hoy = Utc::now().date_naive();
    let primera = hoy + Days::new(100);
    let segunda = hoy + Days::new(200);
    let r = e
        .pedir(
            Method::PATCH,
            &format!("{FLOTA}/vehiculos/{furgo}"),
            Some(&log),
            Some(json!({ "proxima_itv": primera.to_string() })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{FLOTA}/mantenimientos"),
            Some(&log),
            Some(json!({ "vehiculo_id": furgo, "tipo": "itv", "entrada": hoy.to_string() })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let mantenimiento = id(&r.cuerpo);
    let r = e
        .pedir(
            Method::PATCH,
            &format!("{FLOTA}/mantenimientos/{mantenimiento}"),
            Some(&log),
            Some(json!({ "proxima_itv": segunda.to_string() })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let apunte: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT valores_antes, valores_despues FROM nucleo_auditoria \
         WHERE entidad = 'flota_mantenimiento' AND entidad_id = ? AND accion = 'modificacion' \
           AND resultado = 'ok' ORDER BY id DESC LIMIT 1",
    )
    .bind(&mantenimiento)
    .fetch_optional(&e.pool)
    .await
    .expect("auditoría");
    limpiar(&e).await;
    let (antes, despues) = apunte.expect("apunte de la modificación");
    let antes: Value = serde_json::from_str(&antes.unwrap_or_default()).unwrap_or(Value::Null);
    let despues: Value = serde_json::from_str(&despues.unwrap_or_default()).unwrap_or(Value::Null);
    assert_eq!(despues["proxima_itv"], segunda.to_string(), "{despues}");
    assert_eq!(antes["proxima_itv"], primera.to_string(), "{antes}");
}
