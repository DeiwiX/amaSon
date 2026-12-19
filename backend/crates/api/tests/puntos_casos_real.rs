//! Casos de prueba del bloque de puntos de recogida contra una MariaDB real (plan de pruebas del
//! bloque de Kenneth: RF-58, RF-61, RF-63, RN-13, PI-98, RNF-05, RNF-08).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): puntos, solicitudes,
//! direcciones, pedidos y órdenes de la prueba se borran al empezar y al terminar. Los defectos
//! encontrados llevan `#[ignore = "QA-xx: ..."]` hasta que se corrijan (`docs/qa/informe-qa.md`).

mod qa_comun;

use axum::http::{Method, StatusCode};
use chrono::Utc;
use envios::interfaz::{self, DatosRecogida, DireccionDestino, NuevaOrden, Origen};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};
use terceros::servicio::ServicioTerceros;
use terceros::solicitudes::CorreoDeNoRegistrado;

/// Las pruebas comparten usuarios y datos: una cada vez.
static TURNO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const PUNTOS: &str = "/api/v1/puntos/puntos";
const DISPONIBLES: &str = "/api/v1/puntos/disponibles";
const CALLE: &str = "Calle QA Punto Casos";
const ARTICULO: &str = "Prueba QA punto casos";

async fn limpiar(e: &Entorno) {
    let comercio = format!("{}%@comercio.example", e.prefijo);
    let externo = format!("{}%@externo.example", e.prefijo);
    let calle = format!("{CALLE}%");
    let articulo = format!("{ARTICULO}%");
    for (sql, patron) in [
        (
            "UPDATE puntos_punto SET usuario_id = NULL WHERE email LIKE ?",
            comercio.as_str(),
        ),
        (
            "DELETE x FROM envios_entrega_punto x JOIN envios_orden o ON o.id = x.orden_id \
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
            "DELETE r FROM envios_orden_recogida r JOIN envios_orden o ON o.id = r.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE x FROM envios_evento x JOIN envios_paquete q ON q.id = x.paquete_id \
             JOIN envios_envio v ON v.id = q.envio_id JOIN envios_orden o ON o.id = v.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE q FROM envios_paquete q JOIN envios_envio v ON v.id = q.envio_id \
             JOIN envios_orden o ON o.id = v.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE v FROM envios_envio v JOIN envios_orden o ON o.id = v.orden_id \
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
            "DELETE h FROM puntos_horario h JOIN puntos_punto p ON p.id = h.punto_id \
             WHERE p.email LIKE ?",
            comercio.as_str(),
        ),
        (
            "DELETE FROM puntos_punto WHERE email LIKE ?",
            comercio.as_str(),
        ),
        (
            "DELETE FROM terceros_solicitud WHERE email LIKE ?",
            comercio.as_str(),
        ),
    ] {
        sqlx::query(sql)
            .bind(patron)
            .execute(&e.pool)
            .await
            .expect("limpieza");
    }
    e.limpiar().await;
    for (sql, patron) in [
        (
            "DELETE FROM terceros_direccion WHERE linea1 LIKE ?",
            calle.as_str(),
        ),
        (
            "DELETE FROM catalogo_articulo WHERE nombre LIKE ?",
            articulo.as_str(),
        ),
    ] {
        sqlx::query(sql)
            .bind(patron)
            .execute(&e.pool)
            .await
            .expect("limpieza");
    }
}

fn id(r: &Value) -> String {
    r["id"].as_str().expect("id").to_string()
}

fn numero(texto: &str) -> u64 {
    texto.parse().expect("número")
}

/// Correo ficticio de un comercio de la prueba.
fn correo_comercio(e: &Entorno, nombre: &str) -> String {
    format!("{}{nombre}@comercio.example", e.prefijo)
}

/// Solicitud de un comercio que quiere ser punto (RF-61), creada desde su correo.
async fn solicitud(e: &Entorno, nombre: &str) -> String {
    ServicioTerceros::new(e.pool.clone())
        .recibir_correo_de_no_registrado(&CorreoDeNoRegistrado {
            nombre: "Comercio QA",
            email: &correo_comercio(e, nombre),
            telefono: Some("952 000 222"),
            destinatario_usuario_id: None,
            destinatario_email: "info@amason.example",
            asunto: "Queremos ser punto de recogida",
            texto: "Tenemos un local.",
        })
        .await
        .expect("solicitud")
        .to_string()
}

fn alta(solicitud: &str, documento: &str, n: u32, localidad: &str) -> Value {
    json!({
        "solicitud_id": solicitud,
        "nombre_comercio": format!("Comercio QA {n}"),
        "documento_fiscal": documento,
        "direccion": {
            "linea1": format!("{CALLE} {n}"),
            "codigo_postal": "29017",
            "localidad": localidad,
            "provincia": "Málaga",
        },
        "capacidad_maxima": 5,
        "comision": { "centimos": 40 },
        "horarios": [{ "dia_semana": 1, "apertura": "09:00", "cierre": "14:00" }],
    })
}

/// Da de alta un punto y devuelve su id y su código.
async fn punto(
    e: &Entorno,
    raiz: &str,
    n: u32,
    documento: &str,
    localidad: &str,
) -> (String, String) {
    let s = solicitud(e, &format!("tienda{n}")).await;
    let r = e
        .pedir(
            Method::POST,
            PUNTOS,
            Some(raiz),
            Some(alta(&s, documento, n, localidad)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    (
        id(&r.cuerpo),
        r.cuerpo["codigo"].as_str().expect("código").to_string(),
    )
}

// T-PUN-A01 · QA-47 · RF-58, PI-98, RNF-08: un punto de baja que tiene paquetes en su historial no
// se puede eliminar; la respuesta es un conflicto explicado (409), no un error interno (500).
#[tokio::test]
#[ignore = "QA-47: eliminar un punto de baja con paquetes choca con la clave ajena y da 500"]
async fn pi98_eliminar_un_punto_con_paquetes_da_409() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("puntos-casos").await else {
        return;
    };
    limpiar(&e).await;
    let raiz = e.raiz().await;
    for (nombre, rol, departamento) in
        [("compras", "COMPRAS", "COMP"), ("ventas", "VENTAS", "VENT")]
    {
        e.alta(
            &raiz,
            &e.interno(nombre),
            "interno",
            rol,
            Some(departamento),
        )
        .await;
    }
    let usuario_ana = e
        .alta(&raiz, &e.interno("ana"), "cliente", "CLIENTE", None)
        .await;
    let compras = e.entrar(&e.interno("compras")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let (punto_id, punto_codigo) = punto(&e, &raiz, 1, "B77000016", "Málaga").await;

    // Una orden de entrega al punto, como hace el Marketplace (RF-64).
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/catalogo/articulos",
            Some(&compras),
            Some(json!({
                "nombre": format!("{ARTICULO} taza"),
                "precio_venta": { "centimos": 900, "moneda": "EUR" },
                "impuesto": "IVA21",
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let articulo = id(&r.cuerpo);
    let cliente = e.cliente(&ventas, "Ana", 47).await;
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/pedidos/pedidos",
            Some(&ventas),
            Some(json!({
                "cliente_id": cliente,
                "canal": "portal",
                "lineas": [{ "articulo_id": articulo, "cantidad": 1 }],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let pedido_id = numero(&id(&r.cuerpo));
    let pedido_codigo = r.cuerpo["codigo"].as_str().expect("código").to_string();
    let recogidas = [DatosRecogida {
        proveedor_id: None,
        direccion: DireccionDestino {
            destinatario: "Vendedor Ficticio SL",
            linea1: "Polígono de Prueba 4",
            linea2: None,
            codigo_postal: "29590",
            localidad: "Campanillas",
            provincia: "Málaga",
            pais: "ES",
        },
        telefono: None,
        unidades: 1,
    }];
    let nueva = NuevaOrden {
        pedido_id,
        pedido_codigo: &pedido_codigo,
        cliente_usuario_id: Some(numero(&usuario_ana)),
        origen: Origen::Vendedor,
        almacen_id: None,
        unidades: 1,
        destino: DireccionDestino {
            destinatario: "Ana De Prueba",
            linea1: "Calle QA 47",
            linea2: None,
            codigo_postal: "28001",
            localidad: "Madrid",
            provincia: "Madrid",
            pais: "ES",
        },
        direccion_destino_id: None,
        punto_recogida: Some(punto_codigo.as_str()),
        plazo_entrega: Utc::now().date_naive() + chrono::Days::new(3),
        peso_g: Some(400),
        recogidas: &recogidas,
    };
    let mut tx = e.pool.begin().await.expect("transacción");
    interfaz::crear_orden(&mut tx, &nueva, numero(&usuario_ana))
        .await
        .expect("orden al punto");
    tx.commit().await.expect("confirma");

    // Se da de baja (PI-98) y se intenta eliminar.
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{PUNTOS}/{punto_id}?motivo=Cierra%20el%20local"),
            Some(&raiz),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let eliminar = e
        .pedir(
            Method::POST,
            &format!("{PUNTOS}/{punto_id}/eliminar"),
            Some(&raiz),
            None,
        )
        .await;
    let sigue = e
        .pedir(
            Method::GET,
            &format!("{PUNTOS}/{punto_id}"),
            Some(&raiz),
            None,
        )
        .await;
    limpiar(&e).await;
    assert_eq!(sigue.status, StatusCode::OK, "la ficha se conserva");
    assert_eq!(eliminar.status, StatusCode::CONFLICT, "{}", eliminar.cuerpo);
}

// T-PUN-A02 · QA-48 · RN-13, PI-98: dos altas a la vez con el mismo documento fiscal (dos
// solicitudes distintas): una entra (201) y la otra recibe un conflicto (409), nunca un 500.
#[tokio::test]
#[ignore = "QA-48: dos altas a la vez con el mismo documento: la segunda choca con el índice único y da 500"]
async fn rn13_dos_altas_simultaneas_con_el_mismo_documento_dan_409() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("puntos-casos").await else {
        return;
    };
    limpiar(&e).await;
    let raiz = e.raiz().await;
    let mut resultados = Vec::new();
    for intento in 0..5u32 {
        let s1 = solicitud(&e, &format!("doble{intento}a")).await;
        let s2 = solicitud(&e, &format!("doble{intento}b")).await;
        let (a, b) = tokio::join!(
            e.pedir(
                Method::POST,
                PUNTOS,
                Some(&raiz),
                Some(alta(&s1, "B77000024", 10 + intento * 2, "Málaga")),
            ),
            e.pedir(
                Method::POST,
                PUNTOS,
                Some(&raiz),
                Some(alta(&s2, "B77000024", 11 + intento * 2, "Málaga")),
            ),
        );
        resultados.push((a.status, a.cuerpo, b.status, b.cuerpo));
        // Para el siguiente intento, se borra el punto que entrase.
        limpiar_puntos(&e).await;
    }
    limpiar(&e).await;
    for (a, ca, b, cb) in resultados {
        let mut estados = [a, b];
        estados.sort();
        assert_eq!(
            estados,
            [StatusCode::CREATED, StatusCode::CONFLICT],
            "{a}: {ca} · {b}: {cb}"
        );
    }
}

/// Borra solo los puntos de la prueba (con sus horarios), sin tocar usuarios ni solicitudes.
async fn limpiar_puntos(e: &Entorno) {
    let comercio = format!("{}%@comercio.example", e.prefijo);
    for sql in [
        "DELETE h FROM puntos_horario h JOIN puntos_punto p ON p.id = h.punto_id \
         WHERE p.email LIKE ?",
        "DELETE FROM puntos_punto WHERE email LIKE ?",
    ] {
        sqlx::query(sql)
            .bind(&comercio)
            .execute(&e.pool)
            .await
            .expect("limpieza");
    }
}

// T-PUN-B01 · RF-63, RF-58, PI-98, RNF-05: la consulta pública solo ofrece los puntos de alta y
// activos, sin datos de contacto ni documento fiscal.
#[tokio::test]
async fn rf63_la_consulta_publica_solo_ofrece_puntos_disponibles_sin_contacto() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("puntos-casos").await else {
        return;
    };
    limpiar(&e).await;
    let raiz = e.raiz().await;
    let (activo, activo_codigo) = punto(&e, &raiz, 21, "B77000032", "Málaga").await;
    let (apagado, apagado_codigo) = punto(&e, &raiz, 22, "B77000040", "Málaga").await;
    let r = e
        .pedir(
            Method::POST,
            &format!("{PUNTOS}/{apagado}/desactivar"),
            Some(&raiz),
            None,
        )
        .await;
    assert!(r.status.is_success(), "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            &format!("{DISPONIBLES}?codigo_postal=29017&tam=100"),
            None,
            None,
        )
        .await;
    let baja = e
        .pedir(
            Method::DELETE,
            &format!("{PUNTOS}/{activo}?motivo=Prueba"),
            Some(&raiz),
            None,
        )
        .await;
    let tras_baja = e
        .pedir(
            Method::GET,
            &format!("{DISPONIBLES}?codigo_postal=29017&tam=100"),
            None,
            None,
        )
        .await;
    limpiar(&e).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let codigos: Vec<&str> = r.cuerpo["datos"]
        .as_array()
        .expect("lista")
        .iter()
        .filter_map(|p| p["codigo"].as_str())
        .collect();
    assert!(codigos.contains(&activo_codigo.as_str()), "{codigos:?}");
    assert!(
        !codigos.contains(&apagado_codigo.as_str()),
        "desactivado: {codigos:?}"
    );
    let ficha = r.cuerpo["datos"]
        .as_array()
        .expect("lista")
        .iter()
        .find(|p| p["codigo"] == activo_codigo.as_str())
        .expect("el punto activo");
    for privado in [
        "email",
        "telefono",
        "documento_fiscal",
        "persona_contacto",
        "comision",
    ] {
        assert!(ficha.get(privado).is_none(), "{privado} en {ficha}");
    }
    assert_eq!(baja.status, StatusCode::NO_CONTENT, "{}", baja.cuerpo);
    assert!(
        !tras_baja.cuerpo["datos"]
            .as_array()
            .expect("lista")
            .iter()
            .any(|p| p["codigo"] == activo_codigo.as_str()),
        "de baja: {}",
        tras_baja.cuerpo
    );
}

// T-PUN-B02 · QA-49 · RF-63, RNF-01: el cliente busca por localidad como la escribe; «malaga»
// encuentra los puntos de «Málaga», igual que la búsqueda del listado interno, que no distingue
// tildes (cotejamiento `utf8mb4_spanish_ci`).
#[tokio::test]
#[ignore = "QA-49: «malaga» no encuentra los puntos de «Málaga» en la consulta pública"]
async fn rf63_la_busqueda_por_localidad_no_distingue_tildes() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("puntos-casos").await else {
        return;
    };
    limpiar(&e).await;
    let raiz = e.raiz().await;
    let (_, codigo) = punto(&e, &raiz, 31, "B77000016", "Málaga").await;
    let mut vistos = Vec::new();
    for localidad in ["Málaga", "málaga", "malaga", "MALAGA"] {
        let r = e
            .pedir(
                Method::GET,
                &format!(
                    "{DISPONIBLES}?localidad={}&tam=100",
                    localidad.replace('á', "%C3%A1")
                ),
                None,
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        let encontrado = r.cuerpo["datos"]
            .as_array()
            .expect("lista")
            .iter()
            .any(|p| p["codigo"] == codigo.as_str());
        vistos.push((localidad, encontrado));
    }
    limpiar(&e).await;
    assert!(vistos.iter().all(|(_, si)| *si), "{vistos:?}");
}

// T-PUN-C01 · RF-58, PI-98, RNF-05: sin permiso para cambiar puntos, la respuesta es la misma
// exista o no el punto; un documento fiscal de otro punto da 409 y un número de días de custodia
// fuera de rango, 422 en su campo.
#[tokio::test]
async fn rf58_permisos_duplicados_y_limites_al_modificar() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("puntos-casos").await else {
        return;
    };
    limpiar(&e).await;
    let raiz = e.raiz().await;
    e.alta(
        &raiz,
        &e.interno("ventas"),
        "interno",
        "VENTAS",
        Some("VENT"),
    )
    .await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let (uno, _) = punto(&e, &raiz, 41, "B77000016", "Málaga").await;
    let (dos, _) = punto(&e, &raiz, 42, "B77000024", "Málaga").await;
    let cambio = json!({ "capacidad_maxima": 7 });
    let mut sin_permiso = Vec::new();
    for ruta in [format!("{PUNTOS}/{uno}"), format!("{PUNTOS}/999999999")] {
        sin_permiso.push(
            e.pedir(Method::PATCH, &ruta, Some(&ventas), Some(cambio.clone()))
                .await
                .status,
        );
    }
    let duplicado = e
        .pedir(
            Method::PATCH,
            &format!("{PUNTOS}/{dos}"),
            Some(&raiz),
            Some(json!({ "documento_fiscal": "B77000016" })),
        )
        .await;
    let custodia = e
        .pedir(
            Method::PATCH,
            &format!("{PUNTOS}/{dos}"),
            Some(&raiz),
            Some(json!({ "dias_custodia": 31 })),
        )
        .await;
    limpiar(&e).await;
    assert_eq!(
        sin_permiso,
        [StatusCode::FORBIDDEN, StatusCode::FORBIDDEN],
        "la respuesta delata si existe"
    );
    assert_eq!(
        duplicado.status,
        StatusCode::CONFLICT,
        "{}",
        duplicado.cuerpo
    );
    assert_eq!(
        custodia.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        custodia.cuerpo
    );
    assert_eq!(custodia.cuerpo["campo"], "dias_custodia");
}
