//! Simulador del reparto de principio a fin, contra una MariaDB real (ADR-0023, PR 6 del plan;
//! RF-40, RF-48, PI-34, PI-35, D-08, D-10).
//!
//! Se enciende por HTTP (solo el superadministrador), y con un reloj inyectado (sin esperas
//! reales) dos órdenes creadas después recorren todo su camino: preparación, planificación,
//! salida, una entrega con el destinatario ausente y su segundo intento al final de la ruta,
//! vuelta al centro y cierre. Una orden creada antes de encenderlo no se toca. Las posiciones se
//! guardan en la BD y se publican en el bus, también para la clienta (RN-26).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); todo se borra al
//! empezar y al terminar.

mod qa_comun;

use std::sync::{Arc, Mutex};

use axum::http::{Method, StatusCode};
use chrono::{Days, Duration, Utc};
use envios::interfaz::{self, DireccionDestino, NuevaOrden, Origen};
use nucleo::eventos::BusEventos;
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};

const MATRICULA: &str = "PRBSIM1";
const ALMACEN: &str = "PRUEBA-SIM-1";
const CALLE: &str = "Calle de la Prueba Simulador";
const NOMBRE: &str = "Prueba API simulador";
const ZONA: &str = "PRB-SIM";

async fn limpiar(e: &Entorno) {
    let empleados = format!("{}%@amason.example", e.prefijo);
    let calle = format!("{CALLE}%");
    let nombre = format!("{NOMBRE}%");
    let externo = format!("{}%@externo.example", e.prefijo);
    for (sql, patron) in [
        (
            "DELETE FROM notif_notificacion WHERE usuario_id IN \
             (SELECT id FROM ident_usuario WHERE login LIKE ?)",
            empleados.as_str(),
        ),
        (
            "DELETE a FROM reparto_alerta a JOIN reparto_ruta r ON r.id = a.ruta_id \
             JOIN flota_vehiculo v ON v.id = r.vehiculo_id WHERE v.matricula = ?",
            MATRICULA,
        ),
        (
            "DELETE d FROM reparto_decision d JOIN reparto_ruta r ON r.id = d.ruta_propuesta_id \
             JOIN flota_vehiculo v ON v.id = r.vehiculo_id WHERE v.matricula = ?",
            MATRICULA,
        ),
        (
            "DELETE p FROM reparto_posicion p JOIN flota_vehiculo v ON v.id = p.vehiculo_id \
             WHERE v.matricula = ?",
            MATRICULA,
        ),
        (
            "DELETE i FROM reparto_intento i JOIN reparto_parada p ON p.id = i.parada_id \
             JOIN reparto_ruta r ON r.id = p.ruta_id JOIN flota_vehiculo v ON v.id = r.vehiculo_id \
             WHERE v.matricula = ?",
            MATRICULA,
        ),
        (
            "DELETE pp FROM reparto_parada_paquete pp JOIN reparto_parada p ON p.id = pp.parada_id \
             JOIN reparto_ruta r ON r.id = p.ruta_id JOIN flota_vehiculo v ON v.id = r.vehiculo_id \
             WHERE v.matricula = ?",
            MATRICULA,
        ),
        (
            "DELETE p FROM reparto_parada p JOIN reparto_ruta r ON r.id = p.ruta_id \
             JOIN flota_vehiculo v ON v.id = r.vehiculo_id WHERE v.matricula = ?",
            MATRICULA,
        ),
        (
            "DELETE r FROM reparto_ruta r JOIN flota_vehiculo v ON v.id = r.vehiculo_id \
             WHERE v.matricula = ?",
            MATRICULA,
        ),
        (
            "DELETE a FROM flota_asignacion a JOIN flota_vehiculo v ON v.id = a.vehiculo_id \
             WHERE v.matricula = ?",
            MATRICULA,
        ),
        ("DELETE FROM flota_vehiculo WHERE matricula = ?", MATRICULA),
        (
            "DELETE FROM rrhh_empleado WHERE email_corporativo LIKE ?",
            empleados.as_str(),
        ),
        (
            "UPDATE reparto_codigo_postal SET zona_id = NULL WHERE zona_id IN \
             (SELECT id FROM reparto_zona WHERE codigo = ?)",
            ZONA,
        ),
        ("DELETE FROM reparto_zona WHERE codigo = ?", ZONA),
    ] {
        sqlx::query(sql)
            .bind(patron)
            .execute(&e.pool)
            .await
            .expect("limpieza");
    }
    // Las zonas de prueba de Málaga vuelven a tener sus códigos postales.
    sqlx::query(
        "UPDATE reparto_codigo_postal c JOIN reparto_zona z \
         ON JSON_CONTAINS(z.codigos_postales, JSON_QUOTE(c.codigo_postal)) \
         SET c.zona_id = z.id WHERE z.codigo LIKE 'MLG-%'",
    )
    .execute(&e.pool)
    .await
    .expect("zonas de Málaga");
    // Órdenes, envíos y paquetes de los pedidos de la prueba.
    for (sql, patron) in [
        (
            "DELETE d FROM reparto_decision d JOIN envios_orden o ON o.id = d.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE x FROM envios_evento x JOIN envios_paquete q ON q.id = x.paquete_id \
             JOIN envios_envio e ON e.id = q.envio_id JOIN envios_orden o ON o.id = e.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE x FROM envios_cancelacion x JOIN envios_envio e ON e.id = x.envio_id \
             JOIN envios_orden o ON o.id = e.orden_id JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE x FROM envios_paquete x JOIN envios_envio e ON e.id = x.envio_id \
             JOIN envios_orden o ON o.id = e.orden_id JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE e FROM envios_envio e JOIN envios_orden o ON o.id = e.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE a FROM envios_aviso a JOIN envios_orden o ON o.id = a.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE ev FROM envios_orden_evento ev JOIN envios_orden o ON o.id = ev.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE r FROM envios_orden_recogida r JOIN envios_orden o ON o.id = r.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE o FROM envios_orden o JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE p FROM pedidos_pedido p JOIN terceros_cliente c ON c.id = p.cliente_id \
             WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE cd FROM terceros_cliente_direccion cd \
             JOIN terceros_cliente c ON c.id = cd.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE FROM terceros_cliente WHERE email LIKE ?",
            externo.as_str(),
        ),
        ("DELETE FROM almacen_almacen WHERE codigo = ?", ALMACEN),
        (
            "DELETE FROM terceros_direccion WHERE linea1 LIKE ?",
            calle.as_str(),
        ),
        (
            "DELETE FROM catalogo_articulo WHERE nombre LIKE ?",
            nombre.as_str(),
        ),
    ] {
        sqlx::query(sql)
            .bind(patron)
            .execute(&e.pool)
            .await
            .expect("limpieza");
    }
    // El simulador vuelve a quedar apagado y sin «desde» (D-08).
    sqlx::query(
        "UPDATE nucleo_parametro SET valor = CASE clave \
           WHEN 'simulador.activo' THEN 'no' WHEN 'simulador.velocidad' THEN '1' \
           WHEN 'simulador.desde' THEN '' END \
         WHERE clave IN ('simulador.activo', 'simulador.velocidad', 'simulador.desde')",
    )
    .execute(&e.pool)
    .await
    .expect("parámetros del simulador");
    e.limpiar().await;
}

fn id(r: &Value) -> String {
    r["id"].as_str().expect("id").to_string()
}

fn numero(texto: &str) -> u64 {
    texto.parse().expect("número")
}

fn destino<'a>(nombre: &'a str, linea1: &'a str, codigo_postal: &'a str) -> DireccionDestino<'a> {
    DireccionDestino {
        destinatario: nombre,
        linea1,
        linea2: None,
        codigo_postal,
        localidad: "Málaga",
        provincia: "Málaga",
        pais: "ES",
    }
}

async fn estado_orden(e: &Entorno, orden: u64) -> String {
    let (estado,): (String,) =
        sqlx::query_as("SELECT CAST(estado AS CHAR) FROM envios_orden WHERE id = ?")
            .bind(orden)
            .fetch_one(&e.pool)
            .await
            .expect("estado");
    estado
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn simulador_de_principio_a_fin() {
    let Some(e) = preparar("simulador").await else {
        return;
    };
    limpiar(&e).await;
    let raiz = e.raiz().await;
    let mut cuentas = std::collections::HashMap::new();
    for (nombre, tipo, rol, dpto) in [
        ("admin", "interno", "ADMIN", Some("ADM")),
        ("logistica", "interno", "LOGISTICA", Some("LOG")),
        ("reparte", "interno", "REPARTIDOR", Some("LOG")),
        ("ventas", "interno", "VENTAS", Some("VENT")),
        ("compras", "interno", "COMPRAS", Some("COMP")),
        ("ana", "cliente", "CLIENTE", None),
    ] {
        let usuario = e.alta(&raiz, &e.interno(nombre), tipo, rol, dpto).await;
        cuentas.insert(nombre, usuario);
    }
    let admin = e.entrar(&e.interno("admin")).await;
    let logistica = e.entrar(&e.interno("logistica")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let compras = e.entrar(&e.interno("compras")).await;
    let usuario_ana = numero(&cuentas["ana"]);
    let usuario_reparte = numero(&cuentas["reparte"]);

    // --- El repartidor con su ficha, su furgoneta y la asignación de hoy.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/rrhh/empleados",
            Some(&admin),
            Some(json!({
                "nombre": "Marta",
                "apellidos": "Simulada Ficticia",
                "documento_identidad": qa_comun::dni(41_234_590),
                "email_corporativo": e.interno("marta"),
                "telefono": "600 123 490",
                "direccion": {
                    "linea1": format!("{CALLE} 9"),
                    "codigo_postal": "29001",
                    "localidad": "Málaga",
                    "provincia": "Málaga",
                },
                "departamento": "LOG",
                "es_repartidor": true,
                "permiso_conducir": "B",
                "usuario_id": usuario_reparte.to_string(),
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let empleado = id(&r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/flota/vehiculos",
            Some(&logistica),
            Some(json!({ "matricula": MATRICULA })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let furgoneta = id(&r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/flota/asignaciones",
            Some(&logistica),
            Some(json!({ "vehiculo_id": furgoneta, "empleado_id": empleado })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);

    // --- El centro logístico, en el 29001.
    let direccion_almacen = sqlx::query(
        "INSERT INTO terceros_direccion (linea1, codigo_postal, localidad, provincia, pais) \
         VALUES (?, '29001', 'Málaga', 'Málaga', 'ES')",
    )
    .bind(format!("{CALLE} almacén"))
    .execute(&e.pool)
    .await
    .expect("dirección del almacén")
    .last_insert_id();
    let almacen_id = sqlx::query(
        "INSERT INTO almacen_almacen (codigo, nombre, direccion_id) VALUES (?, 'Centro de prueba', ?)",
    )
    .bind(ALMACEN)
    .bind(direccion_almacen)
    .execute(&e.pool)
    .await
    .expect("almacén")
    .last_insert_id();

    // --- Un artículo, la clienta y su pedido.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/catalogo/articulos",
            Some(&compras),
            Some(json!({
                "nombre": format!("{NOMBRE} lámpara"),
                "precio_venta": { "centimos": 2500, "moneda": "EUR" },
                "impuesto": "IVA21",
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let articulo = id(&r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/clientes",
            Some(&ventas),
            Some(json!({
                "tipo": "particular",
                "nombre": "Ana",
                "apellidos": "Prueba Simulador",
                "documento_fiscal": qa_comun::dni(51_234_590),
                "email": e.externo("ana"),
                "telefono": "600 000 390",
                "direccion": {
                    "linea1": format!("{CALLE} 1"),
                    "codigo_postal": "29017",
                    "localidad": "Málaga",
                    "provincia": "Málaga",
                },
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let cliente = id(&r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/pedidos/pedidos",
            Some(&ventas),
            Some(json!({
                "cliente_id": cliente,
                "canal": "portal",
                "lineas": [{ "articulo_id": articulo, "cantidad": 2 }],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let pedido_id = numero(&id(&r.cuerpo));
    let pedido_codigo = r.cuerpo["codigo"].as_str().expect("código").to_string();

    let plazo = Utc::now().date_naive() + Days::new(3);
    let linea_ana = format!("{CALLE} 1");
    let linea_otra = format!("{CALLE} 2");
    let linea_vieja = format!("{CALLE} 3");
    let base = NuevaOrden {
        pedido_id,
        pedido_codigo: &pedido_codigo,
        cliente_usuario_id: Some(usuario_ana),
        origen: Origen::AlmacenPropio,
        almacen_id: Some(almacen_id),
        unidades: 2,
        destino: destino("Ana Prueba Simulador", &linea_ana, "29017"),
        direccion_destino_id: None,
        punto_recogida: None,
        plazo_entrega: plazo,
        peso_g: Some(3_000),
        recogidas: &[],
    };

    // --- Una orden de antes de encender el simulador: no se toca nunca (D-08).
    let mut tx = e.pool.begin().await.expect("transacción");
    let vieja = interfaz::crear_orden(
        &mut tx,
        &NuevaOrden {
            destino: destino("Orden de la Demo", &linea_vieja, "29001"),
            ..base.clone()
        },
        usuario_ana,
    )
    .await
    .expect("orden anterior")
    .id;
    tx.commit().await.expect("confirma");
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;

    // --- Encender (D-08, D-10): Logística lo consulta pero no lo cambia; solo el
    // superadministrador (ident.parametros_gestionar).
    let ruta_sim = "/api/v1/reparto/simulador";
    let r = e.pedir(Method::GET, ruta_sim, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = e.pedir(Method::GET, ruta_sim, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, ruta_sim, Some(&logistica), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["activo"], false);
    assert_eq!(r.cuerpo["desde"], Value::Null);
    let r = e
        .pedir(
            Method::PUT,
            ruta_sim,
            Some(&logistica),
            Some(json!({ "activo": true })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::PUT,
            ruta_sim,
            Some(&raiz),
            Some(json!({ "velocidad": 0 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "velocidad");
    let r = e
        .pedir(
            Method::PUT,
            ruta_sim,
            Some(&raiz),
            Some(json!({ "activo": true, "velocidad": 1000 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["activo"], true);
    assert_eq!(r.cuerpo["velocidad"], 1000);
    let desde = r.cuerpo["desde"].as_str().expect("desde").to_string();
    // Apagar y volver a encender no mueve el «desde».
    for activo in [false, true] {
        let r = e
            .pedir(
                Method::PUT,
                ruta_sim,
                Some(&raiz),
                Some(json!({ "activo": activo })),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["desde"], desde.as_str());
    }
    // Velocidad, «desde» y los tres cambios de encendido, cada uno en la auditoría.
    let (cambios,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
         WHERE u.login = ? AND a.entidad = 'nucleo_parametro' \
           AND JSON_VALUE(a.valores_despues, '$.clave') LIKE 'simulador.%'",
    )
    .bind(e.interno("root"))
    .fetch_one(&e.pool)
    .await
    .expect("auditoría");
    assert_eq!(cambios, 5);

    // --- Dos órdenes como las del Marketplace, después de encenderlo.
    let mut tx = e.pool.begin().await.expect("transacción");
    let otra = interfaz::crear_orden(
        &mut tx,
        &NuevaOrden {
            destino: destino("Otra Persona", &linea_otra, "29001"),
            ..base.clone()
        },
        usuario_ana,
    )
    .await
    .expect("orden del centro")
    .id;
    let de_ana = interfaz::crear_orden(&mut tx, &base, usuario_ana)
        .await
        .expect("orden de Ana")
        .id;
    tx.commit().await.expect("confirma");

    // --- El simulador con un reloj inyectado: pasos de 2 s, ausente la primera puerta.
    let bus = BusEventos::new(4096);
    let mut oyente = bus.suscribir();
    let tiradas = Arc::new(Mutex::new(vec![0.0_f64]));
    let azar = {
        let tiradas = tiradas.clone();
        move || tiradas.lock().expect("azar").pop().unwrap_or(0.99)
    };
    let mut sim = simulador::Simulador::new(e.pool.clone())
        .con_eventos(bus.clone())
        .con_azar(azar);
    let mut ahora = Utc::now();
    let mut total = simulador::ResumenPaso::default();
    let mut ruta: Option<u64> = None;
    for _ in 0..400 {
        ahora += Duration::seconds(2);
        let r = sim.paso(ahora).await.expect("paso");
        assert!(r.activo);
        total.a_preparacion.extend(r.a_preparacion);
        total.preparadas.extend(r.preparadas);
        total.planificadas.extend(r.planificadas);
        total.iniciadas.extend(r.iniciadas);
        total.intentos.extend(r.intentos);
        total.cerradas.extend(r.cerradas);
        if ruta.is_none() {
            ruta = total.planificadas.first().copied();
        }
        if !total.cerradas.is_empty() {
            break;
        }
    }
    let ruta = ruta.expect("el simulador ha planificado una ruta");
    let mut preparacion = total.a_preparacion.clone();
    preparacion.sort_unstable();
    assert_eq!(preparacion, vec![otra, de_ana], "{total:?}");
    assert_eq!(total.planificadas, vec![ruta], "{total:?}");
    assert_eq!(total.iniciadas, vec![ruta], "{total:?}");
    assert_eq!(total.cerradas, vec![ruta], "{total:?}");
    // Tres intentos: la primera puerta ausente (D-15) y su segundo intento al final.
    let resultados: Vec<&str> = total.intentos.iter().map(|(_, r)| r.as_str()).collect();
    assert_eq!(
        resultados,
        vec!["ausente", "entregado", "entregado"],
        "{total:?}"
    );
    assert_eq!(estado_orden(&e, de_ana).await, "entregada");
    assert_eq!(estado_orden(&e, otra).await, "entregada");
    // La orden de antes no se ha tocado.
    assert_eq!(estado_orden(&e, vieja).await, "recibida");

    // La ruta la planificó e inició el sistema y está cerrada.
    let (estado, iniciada, creado_por): (String, Option<String>, Option<u64>) = sqlx::query_as(
        "SELECT CAST(estado AS CHAR), CAST(iniciada_desde AS CHAR), creado_por \
         FROM reparto_ruta WHERE id = ?",
    )
    .bind(ruta)
    .fetch_one(&e.pool)
    .await
    .expect("ruta");
    assert_eq!(estado, "finalizada");
    assert_eq!(iniciada.as_deref(), Some("sistema"));
    assert_eq!(creado_por, None);
    // Los cambios de estado los hizo el sistema (RF-25).
    let (del_sistema,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM envios_orden_evento WHERE orden_id = ? AND origen = 'sistema'",
    )
    .bind(de_ana)
    .fetch_one(&e.pool)
    .await
    .expect("historial");
    assert!(del_sistema >= 4, "cambios del sistema: {del_sistema}");

    // Posiciones guardadas (D-07): al salir, en cada parada y al volver.
    let (guardadas,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM reparto_posicion WHERE ruta_id = ? AND origen = 'simulacion'",
    )
    .bind(ruta)
    .fetch_one(&e.pool)
    .await
    .expect("posiciones");
    assert!(guardadas >= 4, "posiciones guardadas: {guardadas}");

    // Posiciones publicadas en el bus, con Ana entre quienes ven la furgoneta (RN-26).
    let mut publicadas = 0;
    let mut para_ana = false;
    while let Ok(ev) = oyente.try_recv() {
        if ev.modulo == "reparto" && ev.tipo == simulador::motor::SUCESO_POSICION {
            publicadas += 1;
            assert_eq!(ev.datos["ruta_id"], ruta.to_string().as_str());
            para_ana |= ev.datos["clientes"]
                .as_array()
                .is_some_and(|c| c.iter().any(|u| u == usuario_ana.to_string().as_str()));
        }
    }
    assert!(publicadas >= 3, "posiciones publicadas: {publicadas}");
    assert!(para_ana);

    // --- Apagado, no hace nada.
    let r = e
        .pedir(
            Method::PUT,
            ruta_sim,
            Some(&raiz),
            Some(json!({ "activo": false })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let r = sim
        .paso(ahora + Duration::seconds(2))
        .await
        .expect("paso apagado");
    assert!(!r.activo);

    limpiar(&e).await;
}
