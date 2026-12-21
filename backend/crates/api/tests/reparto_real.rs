//! Rutas de `reparto` de principio a fin, contra una MariaDB real (RF-37, RF-44, RF-49, RF-74;
//! RN-01, RN-15, RN-26; PI-28, PI-49, PI-50; ADR-0023).
//!
//! Un centro logístico en Málaga, una furgoneta con su repartidor y tres órdenes: dos entregas
//! desde el almacén y una recogida en un vendedor. Se planifica el día, se cancela una entrega
//! antes de salir, se inicia la ruta, falla un primer intento (ausente), se entrega en el segundo,
//! se hace la recogida y se cierra la ruta.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); todo se borra al
//! empezar y al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use chrono::{Days, Utc};
use envios::interfaz::{self, DatosRecogida, DireccionDestino, NuevaOrden, Origen};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};

const MATRICULA: &str = "PRBREP1";
const ALMACEN: &str = "PRUEBA-REP-1";
const CALLE: &str = "Calle de la Prueba Reparto";
const NOMBRE: &str = "Prueba API reparto";
const ZONA: &str = "PRB-REP";

async fn limpiar(e: &Entorno) {
    let empleados = format!("{}%@amason.example", e.prefijo);
    let calle = format!("{CALLE}%");
    let nombre = format!("{NOMBRE}%");
    let externo = format!("{}%@externo.example", e.prefijo);
    // Firmas de las entregas y fotos de los justificantes de la prueba: se borran tras sus
    // intentos (el documento tiene propietario y no deja borrar al repartidor antes).
    let firmas: Vec<(u64,)> = sqlx::query_as(
        "SELECT pe.firma_documento_id FROM reparto_prueba_entrega pe \
         JOIN reparto_intento i ON i.id = pe.intento_id JOIN reparto_parada p ON p.id = i.parada_id \
         JOIN reparto_ruta r ON r.id = p.ruta_id JOIN flota_vehiculo v ON v.id = r.vehiculo_id \
         WHERE v.matricula = ? \
         UNION SELECT i.justificante_documento_id FROM reparto_intento i \
         JOIN reparto_parada p ON p.id = i.parada_id JOIN reparto_ruta r ON r.id = p.ruta_id \
         JOIN flota_vehiculo v ON v.id = r.vehiculo_id \
         WHERE v.matricula = ? AND i.justificante_documento_id IS NOT NULL",
    )
    .bind(MATRICULA)
    .bind(MATRICULA)
    .fetch_all(&e.pool)
    .await
    .expect("firmas");
    for (sql, patron) in [
        (
            "DELETE l FROM reparto_lectura l JOIN reparto_ruta r ON r.id = l.ruta_id \
             JOIN flota_vehiculo v ON v.id = r.vehiculo_id WHERE v.matricula = ?",
            MATRICULA,
        ),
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
    for (firma,) in firmas {
        for sql in [
            "DELETE FROM docs_version WHERE documento_id = ?",
            "DELETE FROM docs_documento WHERE id = ?",
        ] {
            sqlx::query(sql)
                .bind(firma)
                .execute(&e.pool)
                .await
                .expect("firma");
        }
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
async fn reparto_del_dia_por_http() {
    let Some(e) = preparar("reparto").await else {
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
        ("luis", "cliente", "CLIENTE", None),
    ] {
        let usuario = e.alta(&raiz, &e.interno(nombre), tipo, rol, dpto).await;
        cuentas.insert(nombre, usuario);
    }
    let admin = e.entrar(&e.interno("admin")).await;
    let logistica = e.entrar(&e.interno("logistica")).await;
    let reparte = e.entrar(&e.interno("reparte")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let compras = e.entrar(&e.interno("compras")).await;
    let ana = e.entrar(&e.interno("ana")).await;
    let luis = e.entrar(&e.interno("luis")).await;
    let usuario_ana = numero(&cuentas["ana"]);
    let usuario_reparte = numero(&cuentas["reparte"]);

    // --- Zonas (PI-28): 401 sin sesión, 403 para ventas, las seis de Málaga para Logística.
    let zonas = "/api/v1/reparto/zonas";
    let r = e.pedir(Method::GET, zonas, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = e.pedir(Method::GET, zonas, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e.pedir(Method::GET, zonas, Some(&logistica), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let malaga: Vec<&Value> = r
        .cuerpo
        .as_array()
        .expect("lista")
        .iter()
        .filter(|z| z["codigo"].as_str().is_some_and(|c| c.starts_with("MLG-")))
        .collect();
    assert_eq!(malaga.len(), 6);
    // Logística no mantiene zonas (matriz): 403; administración sí.
    let nueva_zona =
        json!({ "codigo": "prb-rep", "nombre": "Zona de prueba", "codigos_postales": ["29590"] });
    let r = e
        .pedir(
            Method::POST,
            zonas,
            Some(&logistica),
            Some(nueva_zona.clone()),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            zonas,
            Some(&admin),
            Some(json!({ "codigo": "PRB-REP", "nombre": "Mal", "codigos_postales": ["2959"] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "codigos_postales");
    let r = e
        .pedir(Method::POST, zonas, Some(&admin), Some(nueva_zona.clone()))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["codigo"], ZONA);
    let zona = id(&r.cuerpo);
    let r = e
        .pedir(Method::POST, zonas, Some(&admin), Some(nueva_zona))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{zonas}/{zona}"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{zonas}/{zona}?motivo=Ya%20no%20se%20usa"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["de_alta"], false);
    let r = e
        .pedir(
            Method::POST,
            &format!("{zonas}/{zona}/reactivar"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["de_alta"], true);
    let r = e
        .pedir(
            Method::PATCH,
            &format!("{zonas}/abc"),
            Some(&admin),
            Some(json!({ "nombre": "X", "codigos_postales": ["29001"] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- El repartidor con su ficha, su furgoneta y la asignación de hoy.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/rrhh/empleados",
            Some(&admin),
            Some(json!({
                "nombre": "Sergio",
                "apellidos": "Reparto Ficticio",
                "documento_identidad": qa_comun::dni(41_234_567),
                "email_corporativo": e.interno("sergio"),
                "telefono": "600 123 457",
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
                "apellidos": "Prueba Reparto",
                "documento_fiscal": qa_comun::dni(51_234_568),
                "email": e.externo("ana"),
                "telefono": "600 000 302",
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

    // --- Tres órdenes como las del Marketplace: dos desde el almacén (Este y Centro) y una del
    // vendedor (Teatinos). Las del almacén se preparan, como hará el simulador.
    let plazo = Utc::now().date_naive() + Days::new(3);
    let linea_ana = format!("{CALLE} 1");
    let linea_otra = format!("{CALLE} 2");
    let recogidas = [DatosRecogida {
        proveedor_id: None,
        direccion: destino("Vendedor Ficticio SL", "Avenida de la Prueba 4", "29010"),
        telefono: None,
        unidades: 2,
    }];
    let base = NuevaOrden {
        pedido_id,
        pedido_codigo: &pedido_codigo,
        cliente_usuario_id: Some(usuario_ana),
        origen: Origen::AlmacenPropio,
        almacen_id: Some(almacen_id),
        unidades: 2,
        destino: destino("Ana Prueba Reparto", &linea_ana, "29017"),
        direccion_destino_id: None,
        punto_recogida: None,
        plazo_entrega: plazo,
        peso_g: Some(3_000),
        recogidas: &[],
    };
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
    let del_vendedor = interfaz::crear_orden(
        &mut tx,
        &NuevaOrden {
            origen: Origen::Vendedor,
            almacen_id: None,
            recogidas: &recogidas,
            ..base.clone()
        },
        usuario_ana,
    )
    .await
    .expect("orden del vendedor")
    .id;
    // La de Ana, la última: es la que sale en su seguimiento.
    let de_ana = interfaz::crear_orden(&mut tx, &base, usuario_ana)
        .await
        .expect("orden de Ana")
        .id;
    for orden in [de_ana, otra] {
        interfaz::avanzar(
            &mut tx,
            orden,
            interfaz::Estado::EnPreparacion,
            interfaz::OrigenCambio::Sistema,
            None,
            None,
        )
        .await
        .expect("a preparación");
        interfaz::marcar_preparada(&mut tx, orden)
            .await
            .expect("preparada");
    }
    tx.commit().await.expect("confirma");

    // --- Planificar (RF-37): ventas no puede (403); Logística sí; el mismo día, otra vez no.
    let fecha = Utc::now().date_naive() + Days::new(30);
    let planificar = "/api/v1/reparto/planificar";
    let r = e
        .pedir(
            Method::POST,
            planificar,
            Some(&ventas),
            Some(json!({ "fecha": fecha })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            planificar,
            Some(&logistica),
            Some(json!({ "fecha": "17/12/2026" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            planificar,
            Some(&logistica),
            Some(json!({ "fecha": fecha })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(
        r.cuerpo["rutas"].as_array().map(Vec::len),
        Some(1),
        "{}",
        r.cuerpo
    );
    assert_eq!(r.cuerpo["paradas"], 3, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["sin_hueco"], json!([]));
    assert_eq!(r.cuerpo["sin_coordenadas"], json!([]));
    let ruta = r.cuerpo["rutas"][0].as_str().expect("ruta").to_string();
    let r = e
        .pedir(
            Method::POST,
            planificar,
            Some(&logistica),
            Some(json!({ "fecha": fecha })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    assert_eq!(estado_orden(&e, de_ana).await, "en_transito");
    assert_eq!(estado_orden(&e, otra).await, "en_transito");
    assert_eq!(estado_orden(&e, del_vendedor).await, "recogida_pendiente");

    // --- Rutas del día y la ruta: horas estimadas en orden; el repartidor ve la suya.
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/reparto/rutas?fecha={fecha}"),
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo.as_array().map(Vec::len), Some(1));
    let paradas = r.cuerpo[0]["paradas"].as_array().expect("paradas").clone();
    assert_eq!(paradas.len(), 3);
    let horas: Vec<&str> = paradas
        .iter()
        .map(|p| p["hora_estimada"].as_str().expect("hora"))
        .collect();
    assert!(horas.windows(2).all(|w| w[0] < w[1]), "{horas:?}");
    let parada_de = |orden: u64| -> String {
        paradas
            .iter()
            .find(|p| p["orden_id"] == orden.to_string().as_str())
            .map(|p| p["id"].as_str().expect("id").to_string())
            .expect("parada")
    };
    let parada_ana = parada_de(de_ana);
    let parada_vendedor = parada_de(del_vendedor);
    assert!(
        paradas
            .iter()
            .any(|p| p["tipo"] == "recogida" && p["codigo_postal"] == "29010")
    );
    let ficha_ruta = format!("/api/v1/reparto/rutas/{ruta}");
    let r = e.pedir(Method::GET, &ficha_ruta, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e
        .pedir(Method::GET, &ficha_ruta, Some(&reparte), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/reparto/mis-rutas",
            Some(&reparte),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo
            .as_array()
            .expect("lista")
            .iter()
            .any(|x| x["id"] == ruta.as_str())
    );
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/reparto/rutas/999999999",
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Envíos sin ruta (todo está planificado) y cambio de repartidor (RF-37, RF-38).
    let sin_ruta = "/api/v1/reparto/ordenes-sin-ruta";
    let r = e.pedir(Method::GET, sin_ruta, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e.pedir(Method::GET, sin_ruta, Some(&logistica), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        !r.cuerpo
            .as_array()
            .expect("lista")
            .iter()
            .any(|o| o["orden_id"] == de_ana.to_string().as_str()),
        "{}",
        r.cuerpo
    );
    let r = e
        .pedir(Method::GET, &ficha_ruta, Some(&logistica), None)
        .await;
    let repartidor = r.cuerpo["repartidor_id"]
        .as_str()
        .expect("repartidor")
        .to_string();
    let r = e
        .pedir(
            Method::PATCH,
            &ficha_ruta,
            Some(&ventas),
            Some(json!({ "repartidor_id": repartidor })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::PATCH,
            &ficha_ruta,
            Some(&logistica),
            Some(json!({ "repartidor_id": "999999999" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::PATCH,
            &ficha_ruta,
            Some(&logistica),
            Some(json!({ "repartidor_id": repartidor })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["repartidor_id"], repartidor.as_str());

    // --- Seguimiento de Ana con sesión (D-05): sin posición; Luis no lo ve (404); ventas, 403.
    let seguimiento = format!("/api/v1/reparto/seguimiento/{pedido_codigo}");
    let r = e.pedir(Method::GET, &seguimiento, Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "en_transito");
    assert!(r.cuerpo["paradas_antes"].is_u64(), "{}", r.cuerpo);
    assert!(r.cuerpo["hora_estimada"].is_string());
    assert!(r.cuerpo.get("latitud").is_none());
    let r = e.pedir(Method::GET, &seguimiento, Some(&luis), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = e
        .pedir(Method::GET, &seguimiento, Some(&ventas), None)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    // --- Seguimiento público con el número (RF-135, PI-110): la ruta aún no ha salido, así que
    // muestra el almacén y las paradas de antes.
    let publico = format!("/api/v1/envios/seguimiento/{pedido_codigo}");
    let r = e.pedir(Method::GET, &publico, None, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let directo = &r.cuerpo["directo"];
    assert_eq!(directo["visible"], false, "{}", r.cuerpo);
    assert_eq!(directo["en_curso"], false, "{}", r.cuerpo);
    assert_eq!(directo["umbral"], 0, "{}", r.cuerpo);
    assert!(directo["paradas_antes"].is_u64(), "{}", r.cuerpo);
    assert!(directo["posicion"].is_null(), "{}", r.cuerpo);
    let ubicacion = &r.cuerpo["ubicacion"];
    assert_eq!(ubicacion["tipo"], "almacen", "{}", r.cuerpo);
    assert!(ubicacion["latitud"].is_number(), "{}", r.cuerpo);
    assert!(ubicacion["nombre"].is_string(), "{}", r.cuerpo);

    // --- Se cancela la otra entrega antes de salir (RF-74): la parada se anula y el repartidor
    // recibe un aviso que debe confirmar (RF-55).
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/envios/ordenes/{otra}/estado"),
            Some(&logistica),
            Some(json!({ "estado": "cancelada", "nota": "La clienta ya no lo quiere" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let avisados = reparto::servicio::ServicioReparto::new(e.pool.clone())
        .atender_cancelacion(otra)
        .await
        .expect("cancelación");
    assert_eq!(avisados, vec![usuario_reparte]);
    let (confirmar,): (bool,) = sqlx::query_as(
        "SELECT requiere_confirmacion FROM notif_notificacion WHERE usuario_id = ? \
         AND evento = 'reparto.pedido_cancelado' ORDER BY id DESC LIMIT 1",
    )
    .bind(usuario_reparte)
    .fetch_one(&e.pool)
    .await
    .expect("aviso al repartidor");
    assert!(confirmar);

    // --- Escaneo de bultos (RF-21, RF-49): la hoja por bultos y «cargar» antes de salir.
    let (qr_ana,): (String,) = sqlx::query_as(
        "SELECT p.codigo_qr FROM envios_paquete p JOIN envios_envio e ON e.id = p.envio_id \
         WHERE e.orden_id = ? ORDER BY p.id LIMIT 1",
    )
    .bind(de_ana)
    .fetch_one(&e.pool)
    .await
    .expect("QR de Ana");
    let r = e
        .pedir(Method::GET, "/api/v1/reparto/mi-ruta", Some(&ventas), None)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e
        .pedir(Method::GET, "/api/v1/reparto/mi-ruta", Some(&reparte), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["id"], ruta.as_str());
    assert_eq!(r.cuerpo["vehiculo"], MATRICULA);
    let bulto_ana = |hoja: &Value| -> Value {
        hoja["paradas"]
            .as_array()
            .expect("paradas")
            .iter()
            .flat_map(|p| p["bultos"].as_array().expect("bultos").clone())
            .find(|b| b["codigo_qr"] == qr_ana.as_str())
            .expect("bulto de Ana")
    };
    let b = bulto_ana(&r.cuerpo);
    assert_eq!(b["estado"], "preparado");
    assert_eq!(b["accion"], "entregar");
    let lecturas = "/api/v1/reparto/lecturas";
    let r = e
        .pedir(
            Method::POST,
            lecturas,
            Some(&reparte),
            Some(json!({ "codigo_qr": "NO-EXISTE-01", "accion": "cargar" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            lecturas,
            Some(&ventas),
            Some(json!({ "codigo_qr": qr_ana, "accion": "cargar" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e
        .pedir(
            Method::POST,
            lecturas,
            Some(&reparte),
            Some(json!({ "codigo_qr": qr_ana.to_lowercase(), "accion": "cargar" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "en_reparto");
    let r = e
        .pedir(
            Method::POST,
            lecturas,
            Some(&reparte),
            Some(json!({ "codigo_qr": qr_ana, "accion": "cargar" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Iniciar: solo planificada; la entrega pasa a «en reparto».
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha_ruta}/iniciar"),
            Some(&ventas),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha_ruta}/iniciar"),
            Some(&reparte),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "en_curso");
    assert!(
        r.cuerpo["paradas"]
            .as_array()
            .expect("paradas")
            .iter()
            .any(|p| p["orden_id"] == otra.to_string().as_str() && p["estado"] == "anulada")
    );
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha_ruta}/iniciar"),
            Some(&reparte),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(estado_orden(&e, de_ana).await, "en_reparto");

    // --- Ya en reparto, cualquiera con el número ve la furgoneta (aún en el centro, sin hora de
    // posición) y el destino, redondeados a unos 100 m [PROVISIONAL · PI-112].
    let r = e.pedir(Method::GET, &publico, None, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let directo = &r.cuerpo["directo"];
    assert_eq!(directo["visible"], true, "{}", r.cuerpo);
    assert_eq!(directo["en_curso"], true, "{}", r.cuerpo);
    assert!(
        r.cuerpo.get("ubicacion").is_some_and(Value::is_null),
        "{}",
        r.cuerpo
    );
    let redondeado = |v: &Value| {
        let x = v.as_f64().expect("coordenada");
        ((x * 1000.0).round() - x * 1000.0).abs() < 1e-6
    };
    for campo in ["posicion", "destino"] {
        assert!(redondeado(&directo[campo]["latitud"]), "{}", r.cuerpo);
        assert!(redondeado(&directo[campo]["longitud"]), "{}", r.cuerpo);
    }
    assert!(directo["posicion"]["momento"].is_null(), "{}", r.cuerpo);
    assert!(directo["minutos"].is_u64(), "{}", r.cuerpo);
    assert!(r.cuerpo.get("destinatario").is_none());
    // Con el umbral a una parada y otras por delante, deja de verse.
    sqlx::query(
        "UPDATE nucleo_parametro SET valor = '1' WHERE clave = 'reparto.paradas_ver_posicion'",
    )
    .execute(&e.pool)
    .await
    .expect("umbral");
    let r = e.pedir(Method::GET, &publico, None, None).await;
    let antes = r.cuerpo["directo"]["paradas_antes"]
        .as_u64()
        .expect("paradas");
    assert_eq!(r.cuerpo["directo"]["visible"], antes == 0, "{}", r.cuerpo);
    sqlx::query(
        "UPDATE nucleo_parametro SET valor = '0' WHERE clave = 'reparto.paradas_ver_posicion'",
    )
    .execute(&e.pool)
    .await
    .expect("umbral");

    // --- Con el simulador encendido, una ruta que lleva una persona (planificada por Logística e
    // iniciada por el repartidor) no la atiende el simulador, pero su furgoneta sí se mueve: el
    // cliente ve el mapa (RF-135) sin que se entregue nada solo (D-08, 21 dic 2026).
    let claves = ["simulador.activo", "simulador.desde", "simulador.velocidad"];
    let mut previos = Vec::new();
    for clave in claves {
        let valor: Option<(String,)> =
            sqlx::query_as("SELECT valor FROM nucleo_parametro WHERE clave = ?")
                .bind(clave)
                .fetch_optional(&e.pool)
                .await
                .expect("parámetro");
        previos.push((clave, valor.map(|(v,)| v)));
    }
    let poner = |clave: &'static str, valor: String| {
        let pool = e.pool.clone();
        async move {
            sqlx::query(
                "INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) \
                 VALUES (?, ?, 'texto', 'prueba') ON DUPLICATE KEY UPDATE valor = VALUES(valor)",
            )
            .bind(clave)
            .bind(valor)
            .execute(&pool)
            .await
            .expect("parámetro del simulador");
        }
    };
    poner("simulador.activo", "si".into()).await;
    poner("simulador.desde", Utc::now().to_rfc3339()).await;
    poner("simulador.velocidad", "1000".into()).await;
    let mut sim = simulador::Simulador::new(e.pool.clone());
    let mut ahora = Utc::now();
    for _ in 0..5 {
        ahora += chrono::Duration::seconds(2);
        let paso = sim.paso(ahora).await.expect("paso del simulador");
        assert!(paso.activo);
        assert!(paso.intentos.is_empty(), "{paso:?}");
        assert!(paso.cerradas.is_empty(), "{paso:?}");
    }
    for (clave, valor) in previos {
        match valor {
            Some(v) => poner(clave, v).await,
            None => {
                sqlx::query("DELETE FROM nucleo_parametro WHERE clave = ?")
                    .bind(clave)
                    .execute(&e.pool)
                    .await
                    .expect("parámetro");
            }
        }
    }
    let (movidas,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM reparto_posicion WHERE ruta_id = ? AND origen = 'simulacion'",
    )
    .bind(&ruta)
    .fetch_one(&e.pool)
    .await
    .expect("posiciones");
    assert!(movidas >= 1, "posiciones simuladas: {movidas}");
    assert_eq!(estado_orden(&e, de_ana).await, "en_reparto");
    let r = e.pedir(Method::GET, &publico, None, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["directo"]["visible"], true, "{}", r.cuerpo);
    assert!(
        r.cuerpo["directo"]["posicion"]["momento"].is_string(),
        "{}",
        r.cuerpo
    );

    // --- Envíos nuevos a mitad de ruta (§2.4, PI-108): uno junto al centro entra solo; otro de
    // otra zona queda pendiente de decidir y se acepta a mano, fuera de ruta (RN-25).
    let linea_cerca = format!("{CALLE} 5");
    let linea_lejos = format!("{CALLE} 6");
    let mut tx = e.pool.begin().await.expect("transacción");
    let cerca = interfaz::crear_orden(
        &mut tx,
        &NuevaOrden {
            destino: destino("Vecina del Centro", &linea_cerca, "29001"),
            ..base.clone()
        },
        usuario_ana,
    )
    .await
    .expect("orden cercana")
    .id;
    let de_otra_zona = interfaz::crear_orden(
        &mut tx,
        &NuevaOrden {
            destino: destino("Vecino del Este", &linea_lejos, "29018"),
            ..base.clone()
        },
        usuario_ana,
    )
    .await
    .expect("orden de otra zona")
    .id;
    let mut resultados = Vec::new();
    for orden in [cerca, de_otra_zona] {
        interfaz::avanzar(
            &mut tx,
            orden,
            interfaz::Estado::EnPreparacion,
            interfaz::OrigenCambio::Sistema,
            None,
            None,
        )
        .await
        .expect("a preparación");
        interfaz::marcar_preparada(&mut tx, orden)
            .await
            .expect("preparada");
        resultados.push(
            reparto::interfaz::insertar_orden(&mut tx, orden)
                .await
                .expect("inserción"),
        );
    }
    tx.commit().await.expect("confirma");
    assert!(
        matches!(
            resultados[0],
            reparto::insercion::ResultadoInsercion::Insertada {
                fuera_de_ruta: false,
                ..
            }
        ),
        "{:?}",
        resultados[0]
    );
    assert_eq!(estado_orden(&e, cerca).await, "en_reparto");
    let reparto::insercion::ResultadoInsercion::Pendiente { decision_id } = resultados[1] else {
        panic!("se esperaba una decisión pendiente: {:?}", resultados[1]);
    };
    let decisiones = "/api/v1/reparto/decisiones";
    let r = e.pedir(Method::GET, decisiones, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e
        .pedir(Method::GET, decisiones, Some(&logistica), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo
            .as_array()
            .expect("lista")
            .iter()
            .any(|d| d["id"] == decision_id.to_string().as_str()
                && d["ruta_propuesta_id"] == ruta.as_str())
    );
    let r = e
        .pedir(
            Method::POST,
            &format!("{decisiones}/{decision_id}/aceptar"),
            Some(&logistica),
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["fuera_de_ruta"], true);
    assert_eq!(estado_orden(&e, de_otra_zona).await, "en_reparto");
    let r = e
        .pedir(
            Method::POST,
            &format!("{decisiones}/{decision_id}/posponer"),
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    // Añadirla otra vez a mano: ya tiene parada (409).
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha_ruta}/paradas"),
            Some(&logistica),
            Some(json!({ "orden_id": de_otra_zona.to_string() })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Mover una parada (RF-132): la última pasa a ser la primera pendiente.
    let r = e
        .pedir(Method::GET, &ficha_ruta, Some(&logistica), None)
        .await;
    let pendientes: Vec<(String, u64)> = r.cuerpo["paradas"]
        .as_array()
        .expect("paradas")
        .iter()
        .filter(|p| p["estado"] == "pendiente")
        .map(|p| {
            (
                p["id"].as_str().expect("id").to_string(),
                p["orden"].as_u64().expect("orden"),
            )
        })
        .collect();
    let (ultima, _) = pendientes.last().expect("última").clone();
    let primera = pendientes[0].1;
    let r = e
        .pedir(
            Method::PATCH,
            &format!("/api/v1/reparto/paradas/{ultima}"),
            Some(&logistica),
            Some(json!({ "orden": primera })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo["paradas"]
            .as_array()
            .expect("paradas")
            .iter()
            .any(|p| p["id"] == ultima.as_str() && p["orden"] == primera)
    );
    let r = e
        .pedir(
            Method::PATCH,
            &format!("/api/v1/reparto/paradas/{ultima}"),
            Some(&logistica),
            Some(json!({ "orden": 999 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);

    // --- Posiciones y alertas (RF-41, PI-36): a 8 km al norte, desvío; la segunda vez el mismo
    // episodio; Luis no envía posiciones (403).
    let posiciones = "/api/v1/reparto/posiciones";
    let lejos = json!({ "ruta_id": ruta, "latitud": 36.80, "longitud": -4.42 });
    let r = e
        .pedir(Method::POST, posiciones, Some(&luis), Some(lejos.clone()))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            posiciones,
            Some(&reparte),
            Some(lejos.clone()),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let alerta = r.cuerpo["alerta_id"].as_str().expect("alerta").to_string();
    let r = e
        .pedir(Method::POST, posiciones, Some(&reparte), Some(lejos))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert!(r.cuerpo["alerta_id"].is_null());
    let alertas = "/api/v1/reparto/alertas";
    let r = e.pedir(Method::GET, alertas, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e
        .pedir(
            Method::GET,
            &format!("{alertas}?estado=abierta"),
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let tipos: Vec<&str> = r
        .cuerpo
        .as_array()
        .expect("lista")
        .iter()
        .filter(|a| a["ruta_id"] == ruta.as_str())
        .map(|a| a["tipo"].as_str().expect("tipo"))
        .collect();
    assert!(
        tipos.contains(&"desviacion") && tipos.contains(&"fuera_de_ruta"),
        "{tipos:?}"
    );
    let r = e
        .pedir(
            Method::POST,
            &format!("{alertas}/{alerta}/cerrar"),
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "cerrada");
    assert!(r.cuerpo["valor"].as_f64().expect("km") > 5.0);
    let r = e
        .pedir(
            Method::POST,
            &format!("{alertas}/{alerta}/ver"),
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);

    // --- Primer intento: ausente → otra vez al final de la ruta (D-15); resultado raro, 422.
    let intento = |parada: &str| format!("/api/v1/reparto/paradas/{parada}/intentos");
    let r = e
        .pedir(
            Method::POST,
            &intento(&parada_ana),
            Some(&reparte),
            Some(json!({ "resultado": "perdido" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    // Con la foto del justificante (hoja del cliente, bloque 6).
    let foto_png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
    let r = e
        .pedir(
            Method::POST,
            &intento(&parada_ana),
            Some(&reparte),
            Some(json!({ "resultado": "ausente", "observaciones": "No contesta", "justificante": foto_png })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let paradas = r.cuerpo["paradas"].as_array().expect("paradas").clone();
    assert_eq!(paradas.len(), 6);

    // --- T-HOJA-F01 (bloque 6): la parada dice que hay foto; solo la abre quien tiene
    // `reparto.pruebas_entrega_ver` (administración); Logística, el repartidor que la hizo y
    // ventas reciben 403, y queda en la auditoría.
    let con_foto = paradas
        .iter()
        .find(|p| p["id"] == parada_ana.as_str())
        .expect("parada de Ana");
    assert_eq!(con_foto["justificante"], true, "{con_foto}");
    assert!(
        paradas
            .iter()
            .filter(|p| p["id"] != parada_ana.as_str())
            .all(|p| p["justificante"] == false)
    );
    let foto = format!("/api/v1/reparto/paradas/{parada_ana}/justificante");
    for (quien, token) in [
        ("logística", &logistica),
        ("repartidor", &reparte),
        ("ventas", &ventas),
    ] {
        let r = e.pedir(Method::GET, &foto, Some(token), None).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{quien}: {}", r.cuerpo);
    }
    let r = e.pedir(Method::GET, &foto, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = e.pedir(Method::GET, &foto, Some(&admin), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.tipo(), "image/png");
    assert!(r.cuerpo.as_str().is_some_and(|t| t.contains("PNG")));
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/reparto/paradas/{parada_vendedor}/justificante"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    let (denegadas, vistas): (i64, i64) = sqlx::query_as(
        "SELECT CAST(COALESCE(SUM(resultado = 'denegado'), 0) AS SIGNED), \
         CAST(COALESCE(SUM(resultado = 'ok'), 0) AS SIGNED) FROM nucleo_auditoria \
         WHERE modulo = 'reparto' AND accion = 'descarga' AND entidad = 'parada' \
         AND entidad_id = ?",
    )
    .bind(&parada_ana)
    .fetch_one(&e.pool)
    .await
    .expect("apuntes de la foto");
    assert_eq!((denegadas, vistas), (3, 1));
    // El aviso a Flota sale del buzón del repartidor como un correo normal (copia en sus
    // «enviados», por el SMTP propio cuando está en marcha) y llega a Logística, sin la foto.
    let usuario_logistica = numero(&cuentas["logistica"]);
    let (enviados,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
         WHERE b.usuario_id = ? AND m.carpeta = 'enviados' AND m.asunto LIKE 'Entrega fallida%'",
    )
    .bind(usuario_reparte)
    .fetch_one(&e.pool)
    .await
    .expect("enviados del repartidor");
    assert_eq!(enviados, 1);
    let (cuerpo, adjuntos): (String, i64) = sqlx::query_as(
        "SELECT m.cuerpo, (SELECT COUNT(*) FROM correo_adjunto a WHERE a.mensaje_id = m.id) \
         FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
         WHERE b.usuario_id = ? AND m.carpeta = 'entrada' AND m.asunto LIKE 'Entrega fallida%'",
    )
    .bind(usuario_logistica)
    .fetch_one(&e.pool)
    .await
    .expect("correo de Flota");
    assert!(
        cuerpo.contains("Foto del justificante: guardada"),
        "{cuerpo}"
    );
    assert_eq!(adjuntos, 0);
    let segunda = paradas
        .iter()
        .filter(|p| p["orden_id"] == de_ana.to_string().as_str())
        .find(|p| p["estado"] == "pendiente")
        .map(|p| p["id"].as_str().expect("id").to_string())
        .expect("segundo intento");
    assert_eq!(estado_orden(&e, de_ana).await, "en_reparto");
    let r = e
        .pedir(
            Method::POST,
            &intento(&parada_ana),
            Some(&reparte),
            Some(json!({ "resultado": "entregado" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    // Sin la prueba no se entrega (RN-02); con ella, por el escaneo del bulto.
    let r = e
        .pedir(
            Method::POST,
            &intento(&segunda),
            Some(&reparte),
            Some(json!({ "resultado": "entregado" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let firma = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
    let receptor = |numero: &str| {
        json!({
            "nombre": "Ana Prueba",
            "es_destinatario": true,
            "documento_tipo": "dni",
            "documento_numero": numero,
            "firma": firma,
        })
    };
    let r = e
        .pedir(
            Method::POST,
            lecturas,
            Some(&reparte),
            Some(json!({ "codigo_qr": qr_ana, "accion": "entregar", "receptor": receptor("1") })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            lecturas,
            Some(&reparte),
            Some(json!({ "codigo_qr": qr_ana, "accion": "entregar", "receptor": receptor("12345678Z") })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "recibido");
    assert_eq!(r.cuerpo["intento"], 2);
    assert_eq!(r.cuerpo["documento"], "DNI ****678Z");
    assert_eq!(estado_orden(&e, de_ana).await, "entregada");
    let (documento, firma_id): (Vec<u8>, u64) = sqlx::query_as(
        "SELECT pe.documento_cifrado, pe.firma_documento_id FROM reparto_prueba_entrega pe \
         JOIN reparto_intento i ON i.id = pe.intento_id WHERE i.parada_id = ?",
    )
    .bind(numero(&segunda))
    .fetch_one(&e.pool)
    .await
    .expect("prueba de entrega");
    assert_eq!(documento, b"****678Z");
    let mut conexion = e.pool.acquire().await.expect("conexión");
    let ficha = docs::interfaz::ficha_documento(&mut conexion, firma_id)
        .await
        .expect("firma")
        .expect("documento de la firma");
    assert_eq!(ficha.tipo_mime, "image/png");
    drop(conexion);
    let r = e
        .pedir(Method::GET, "/api/v1/reparto/mi-ruta", Some(&reparte), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let b = bulto_ana(&r.cuerpo);
    assert_eq!(b["estado"], "recibido");
    assert_eq!(b["intentos"], 2);
    let (intentos,): (u8,) = sqlx::query_as(
        "SELECT MAX(i.numero) FROM reparto_intento i JOIN envios_paquete p ON p.id = i.paquete_id \
         JOIN envios_envio e ON e.id = p.envio_id WHERE e.orden_id = ?",
    )
    .bind(de_ana)
    .fetch_one(&e.pool)
    .await
    .expect("intentos");
    assert_eq!(intentos, 2);

    // --- Recogida en el vendedor.
    let r = e
        .pedir(
            Method::POST,
            &intento(&parada_vendedor),
            Some(&reparte),
            Some(json!({ "resultado": "entregado" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(estado_orden(&e, del_vendedor).await, "recogida");

    // --- Cerrar: lo recogido y lo cancelado entran en el almacén (RN-08, RN-10).
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha_ruta}/cerrar"),
            Some(&reparte),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "finalizada");
    let (en_almacen,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM envios_paquete p JOIN envios_envio e ON e.id = p.envio_id \
         WHERE e.orden_id IN (?, ?) AND p.almacen_id = ?",
    )
    .bind(del_vendedor)
    .bind(otra)
    .bind(almacen_id)
    .fetch_one(&e.pool)
    .await
    .expect("paquetes en el almacén");
    assert_eq!(en_almacen, 2);
    let (vuelta,): (bool,) = sqlx::query_as(
        "SELECT c.retorno_almacen_en IS NOT NULL AND c.durante_reparto FROM envios_cancelacion c \
         JOIN envios_envio e ON e.id = c.envio_id WHERE e.orden_id = ?",
    )
    .bind(otra)
    .fetch_one(&e.pool)
    .await
    .expect("vuelta de la cancelada");
    assert!(vuelta);
    // Lo recogido al vendedor queda listo para salir otro día (plan §2.2).
    let mut conexion = e.pool.acquire().await.expect("conexión");
    let listos = interfaz::paquetes_listos(&mut conexion, almacen_id)
        .await
        .expect("listos");
    assert!(listos.iter().any(|p| p.orden_id == del_vendedor));
    drop(conexion);

    limpiar(&e).await;
}
