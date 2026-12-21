//! Casos de prueba de los avisos (`notif`) y del canal de eventos contra una MariaDB real (plan
//! de pruebas del bloque de David, `pruebas/modulos/notif.md`: RF-55, RF-88, RNF-08, RNF-12,
//! RNF-17, PI-77, PI-86, PI-107).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): los usuarios y los
//! avisos de prueba se borran al empezar y al terminar.
//!
//! Ya cubiertos: T-NOTIF-A01 y A02 en las unitarias de `notif::dominio` (`rellenar_plantillas`,
//! `un_aviso_correcto_se_normaliza`); D02, E01 (leer y confirmar) y G01 en `notif_real` y
//! `eventos_real`. Aquí va lo que faltaba.
//!
//! T-NOTIF-G04 espera a la revalidación del canal (`api::eventos::REVALIDACION`, un minuto).

mod qa_comun;

use std::panic::{AssertUnwindSafe, resume_unwind};
use std::sync::Arc;
use std::time::{Duration, Instant};

use api::estado::{EstadoApp, InfoModulo};
use axum::http::{Method, StatusCode};
use futures_util::{FutureExt, StreamExt};
use notif::interfaz::{self, Destino, NuevoAviso};
use nucleo::eventos::BusEventos;
use qa_comun::{Entorno, Respuesta};
use serde_json::Value;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

/// Las pruebas comparten datos: una cada vez.
static TURNO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const AVISOS: &str = "/api/v1/notif/avisos";

type Canal = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn limpiar(e: &Entorno) {
    sqlx::query(
        "DELETE a FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
         WHERE u.login LIKE ?",
    )
    .bind(format!("{}%", e.prefijo))
    .execute(&e.pool)
    .await
    .expect("limpieza de la auditoría");
    e.limpiar().await;
}

async fn probar(caso: impl AsyncFnOnce(&Entorno)) {
    let _turno = TURNO.lock().await;
    let Some(e) = qa_comun::preparar("notifcasos").await else {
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

/// Da de alta un repartidor ficticio y devuelve su id y su token.
async fn repartidor(e: &Entorno, raiz: &str, nombre: &str) -> (u64, String) {
    let correo = e.interno(nombre);
    let id: u64 = e
        .alta(raiz, &correo, "interno", "REPARTIDOR", Some("LOG"))
        .await
        .parse()
        .expect("id");
    (id, e.entrar(&correo).await)
}

async fn avisar(e: &Entorno, usuario: u64, aviso: &NuevoAviso<'_>) -> u64 {
    let mut conexion = e.pool.acquire().await.expect("conexión");
    interfaz::avisar(&mut conexion, &Destino::Usuario(usuario), aviso)
        .await
        .expect("aviso")
}

async fn filas_de(e: &Entorno, usuario: u64) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM notif_notificacion WHERE usuario_id = ?")
        .bind(usuario)
        .fetch_one(&e.pool)
        .await
        .expect("recuento")
}

// ---------------------------------------------------------------------------------------------
// Canal de eventos
// ---------------------------------------------------------------------------------------------

/// Levanta un servidor de verdad con su bus de eventos y devuelve la dirección y el bus.
async fn servidor(e: &Entorno) -> (String, BusEventos) {
    let bus = BusEventos::new(64);
    let app = api::router(EstadoApp {
        pool: e.pool.clone(),
        eventos: bus.clone(),
        modulos: Arc::new(
            qa_comun::MODULOS
                .iter()
                .map(|c| InfoModulo {
                    codigo: (*c).into(),
                    nombre: (*c).into(),
                    version: "0.1.0".into(),
                })
                .collect(),
        ),
        cookies_seguras: true,
        correo_publico: None,
        correo_interno: None,
    });
    let escucha = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("puerto");
    let direccion = escucha.local_addr().expect("dirección").to_string();
    tokio::spawn(async move {
        axum::serve(escucha, app).await.expect("servidor");
    });
    (direccion, bus)
}

async fn conectar(direccion: &str, token: &str) -> Canal {
    let mut peticion = format!("ws://{direccion}/api/v1/eventos")
        .into_client_request()
        .expect("petición");
    peticion.headers_mut().insert(
        "authorization",
        HeaderValue::from_str(&format!("Bearer {token}")).expect("cabecera"),
    );
    let (canal, _) = tokio_tungstenite::connect_async(peticion)
        .await
        .expect("canal abierto");
    canal
}

/// Lo que llega por el canal durante `espera`: mensajes JSON y, si se cierra, su código.
async fn recibir(canal: &mut Canal, espera: Duration) -> (Vec<Value>, Option<u16>) {
    let limite = tokio::time::Instant::now() + espera;
    let mut mensajes = Vec::new();
    loop {
        match tokio::time::timeout_at(limite, canal.next()).await {
            Err(_) => return (mensajes, None),
            Ok(None) | Ok(Some(Err(_))) => return (mensajes, Some(0)),
            Ok(Some(Ok(Message::Close(marco)))) => {
                return (
                    mensajes,
                    Some(marco.map(|m| u16::from(m.code)).unwrap_or(0)),
                );
            }
            Ok(Some(Ok(Message::Text(t)))) => {
                mensajes.push(serde_json::from_str(&t).expect("JSON"));
            }
            Ok(Some(Ok(_))) => {}
        }
    }
}

/// Espera el primer mensaje de ese módulo y tipo, como mucho `espera`.
async fn esperar(canal: &mut Canal, modulo: &str, tipo: &str, espera: Duration) -> Option<Value> {
    let limite = tokio::time::Instant::now() + espera;
    loop {
        match tokio::time::timeout_at(limite, canal.next()).await {
            Err(_) | Ok(None) | Ok(Some(Err(_))) | Ok(Some(Ok(Message::Close(_)))) => return None,
            Ok(Some(Ok(Message::Text(t)))) => {
                let m: Value = serde_json::from_str(&t).expect("JSON");
                if m["modulo"] == modulo && m["tipo"] == tipo {
                    return Some(m);
                }
            }
            Ok(Some(Ok(_))) => {}
        }
    }
}

/// Abre el canal y se salta el saludo y el primer resumen.
async fn abrir(direccion: &str, token: &str) -> Canal {
    let mut canal = conectar(direccion, token).await;
    esperar(&mut canal, "nucleo", "conectado", Duration::from_secs(5))
        .await
        .expect("saludo");
    esperar(&mut canal, "notif", "resumen", Duration::from_secs(5))
        .await
        .expect("resumen inicial");
    canal
}

// ---------------------------------------------------------------------------------------------
// B. Repositorio
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn el_resumen_cuenta_solo_lo_del_usuario_y_leer_no_borra() {
    // T-NOTIF-B01 y T-NOTIF-B02
    probar(async |e| {
        let raiz = e.raiz().await;
        let (ana, t_ana) = repartidor(e, &raiz, "ana").await;
        let (luis, t_luis) = repartidor(e, &raiz, "luis").await;
        let normal = avisar(e, ana, &NuevoAviso::new("envios.estado_cambiado", "E-1")).await;
        let critico = avisar(
            e,
            ana,
            &NuevoAviso::new("reparto.pedido_cancelado", "P-1 cancelado")
                .critico()
                .con_confirmacion(),
        )
        .await;
        avisar(e, ana, &NuevoAviso::new("envios.estado_cambiado", "E-2")).await;
        avisar(e, luis, &NuevoAviso::new("envios.estado_cambiado", "E-3")).await;

        let resumen = |t: String| async move {
            let r = e
                .pedir(Method::GET, &format!("{AVISOS}/resumen"), Some(&t), None)
                .await;
            assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
            r.cuerpo
        };
        let r = resumen(t_ana.clone()).await;
        assert_eq!(
            (
                &r["no_leidos"],
                &r["criticos_no_leidos"],
                &r["sin_confirmar"]
            ),
            (&3.into(), &1.into(), &1.into()),
            "{r}"
        );
        let r = resumen(t_luis.clone()).await;
        assert_eq!(
            (
                &r["no_leidos"],
                &r["criticos_no_leidos"],
                &r["sin_confirmar"]
            ),
            (&1.into(), &0.into(), &0.into()),
            "{r}"
        );

        // Leer, leer todos y confirmar cambian el resumen, pero no borran nada (RNF-08).
        for ruta in [
            format!("{AVISOS}/{normal}/leer"),
            format!("{AVISOS}/leer-todos"),
            format!("{AVISOS}/{critico}/leer"),
            format!("{AVISOS}/{critico}/confirmar"),
        ] {
            let r = e.pedir(Method::POST, &ruta, Some(&t_ana), None).await;
            assert_eq!(r.status, StatusCode::OK, "{ruta}: {}", r.cuerpo);
        }
        let r = resumen(t_ana.clone()).await;
        assert_eq!(
            (
                &r["no_leidos"],
                &r["criticos_no_leidos"],
                &r["sin_confirmar"]
            ),
            (&0.into(), &0.into(), &0.into()),
            "{r}"
        );
        assert_eq!(filas_de(e, ana).await, 3);
        let r = e.pedir(Method::GET, AVISOS, Some(&t_ana), None).await;
        assert_eq!(r.cuerpo["total"], 3, "{}", r.cuerpo);
        let r = e
            .pedir(
                Method::GET,
                &format!("{AVISOS}/{normal}"),
                Some(&t_ana),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        assert!(r.cuerpo["leido_en"].is_string());
        // Lo de Luis sigue sin leer.
        let r = resumen(t_luis).await;
        assert_eq!(r["no_leidos"], 1, "{r}");
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// C. Interfaz entre módulos
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn un_aviso_de_una_transaccion_deshecha_no_queda() {
    // T-NOTIF-C01
    probar(async |e| {
        let raiz = e.raiz().await;
        let (ana, _) = repartidor(e, &raiz, "ana").await;
        let mut tx = e.pool.begin().await.expect("transacción");
        interfaz::avisar(
            &mut tx,
            &Destino::Usuario(ana),
            &NuevoAviso::new("envios.estado_cambiado", "No debe quedar"),
        )
        .await
        .expect("aviso dentro de la transacción");
        tx.rollback().await.expect("deshacer");
        assert_eq!(filas_de(e, ana).await, 0);

        let mut tx = e.pool.begin().await.expect("transacción");
        interfaz::avisar(
            &mut tx,
            &Destino::Usuario(ana),
            &NuevoAviso::new("envios.estado_cambiado", "Sí debe quedar"),
        )
        .await
        .expect("aviso dentro de la transacción");
        tx.commit().await.expect("confirmar");
        assert_eq!(filas_de(e, ana).await, 1);
    })
    .await;
}

#[tokio::test]
async fn pi86_un_aviso_a_quien_no_tiene_cuenta_va_por_correo_y_queda_enviado() {
    // T-NOTIF-C02 [PROVISIONAL · PI-86]: a quien no está dado de alta no le sale correo real
    // (RN-20); el aviso queda guardado como enviado por el canal `correo`.
    probar(async |e| {
        let correo = e.externo("cliente-sin-cuenta");
        let mut conexion = e.pool.acquire().await.expect("conexión");
        let id = interfaz::avisar(
            &mut conexion,
            &Destino::Externo(correo.clone()),
            &NuevoAviso::new("envios.estado_cambiado", "Tu pedido está en camino"),
        )
        .await
        .expect("aviso externo");
        let (canal, destino, enviada): (String, Option<String>, bool) = sqlx::query_as(
            "SELECT CAST(canal AS CHAR), destino_externo, enviada_en IS NOT NULL \
             FROM notif_notificacion WHERE id = ?",
        )
        .bind(id)
        .fetch_one(&mut *conexion)
        .await
        .expect("aviso guardado");
        assert_eq!(canal, "correo");
        assert_eq!(destino.as_deref(), Some(correo.as_str()));
        assert!(enviada);
        assert_eq!(
            interfaz::estado_correo(&mut conexion, id)
                .await
                .expect("estado"),
            None,
            "a quien no está dado de alta no se le encola correo real"
        );

        // Quien no tiene cuenta no puede confirmar nada.
        let r = interfaz::avisar(
            &mut conexion,
            &Destino::Externo(correo),
            &NuevoAviso::new("reparto.pedido_cancelado", "Cancelado").con_confirmacion(),
        )
        .await;
        assert!(
            r.is_err(),
            "un aviso con confirmación a un externo se rechaza"
        );
    })
    .await;
}

#[tokio::test]
async fn un_aviso_de_grupo_llega_una_vez_a_cada_uno() {
    // T-NOTIF-C03
    probar(async |e| {
        let raiz = e.raiz().await;
        let (ana, _) = repartidor(e, &raiz, "ana").await;
        let (luis, _) = repartidor(e, &raiz, "luis").await;
        let (baja, _) = repartidor(e, &raiz, "baja").await;
        let r = e
            .pedir(
                Method::DELETE,
                &format!("/api/v1/ident/usuarios/{baja}"),
                Some(&raiz),
                None,
            )
            .await;
        assert!(r.status.is_success(), "{}", r.cuerpo);

        let mut conexion = e.pool.acquire().await.expect("conexión");
        let ids = interfaz::avisar_a_usuarios(
            &mut conexion,
            &[ana, luis, ana, baja, luis],
            &NuevoAviso::new("reparto.ruta_cambiada", "Cambio de ruta"),
        )
        .await
        .expect("aviso de grupo");
        assert_eq!(ids.len(), 2, "uno por persona activa, sin repetir");
        assert_eq!(filas_de(e, ana).await, 1);
        assert_eq!(filas_de(e, luis).await, 1);
        assert_eq!(
            filas_de(e, baja).await,
            0,
            "a una cuenta de baja no le llega"
        );

        // Por permiso y departamento: los dos repartidores activos de Logística, una vez cada uno.
        let ids = interfaz::avisar_a_quien_puede(
            &mut conexion,
            "notif.mis_avisos_ver",
            Some("LOG"),
            &NuevoAviso::new("reparto.ruta_cambiada", "Otro cambio"),
        )
        .await
        .expect("aviso por permiso");
        let mut unicos = ids.clone();
        unicos.sort_unstable();
        unicos.dedup();
        assert_eq!(unicos.len(), ids.len());
        assert_eq!(filas_de(e, ana).await, 2);
        assert_eq!(filas_de(e, luis).await, 2);
        assert_eq!(filas_de(e, baja).await, 0);
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// D. API
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn los_filtros_y_la_paginacion_del_listado() {
    // T-NOTIF-D01
    probar(async |e| {
        let raiz = e.raiz().await;
        let (ana, t) = repartidor(e, &raiz, "ana").await;
        for i in 0..3 {
            avisar(
                e,
                ana,
                &NuevoAviso::new("envios.estado_cambiado", &format!("E-{i}")),
            )
            .await;
        }
        avisar(
            e,
            ana,
            &NuevoAviso::new("reparto.pedido_cancelado", "P-1")
                .critico()
                .con_confirmacion(),
        )
        .await;
        avisar(e, ana, &NuevoAviso::new("almacen.stock_bajo", "Stock bajo")).await;

        let total = async |consulta: &str| {
            let r = e
                .pedir(Method::GET, &format!("{AVISOS}?{consulta}"), Some(&t), None)
                .await;
            assert_eq!(r.status, StatusCode::OK, "{consulta}: {}", r.cuerpo);
            r.cuerpo
        };
        assert_eq!(total("evento=envios").await["total"], 3);
        assert_eq!(total("evento=envios.estado_cambiado").await["total"], 3);
        assert_eq!(total("evento=reparto").await["total"], 1);
        // El evento es un prefijo literal: `%` y `_` no son comodines.
        assert_eq!(total("evento=%25").await["total"], 0);
        assert_eq!(total("evento=envios_").await["total"], 0);
        assert_eq!(total("prioridad=critica").await["total"], 1);
        assert_eq!(total("sin_confirmar=true").await["total"], 1);
        let p = total("tam=2&pagina=3").await;
        assert_eq!(p["total"], 5);
        assert_eq!(p["datos"].as_array().map(Vec::len), Some(1));
        assert_eq!(p["pagina"], 3);

        let r = e
            .pedir(
                Method::POST,
                &format!("{AVISOS}/leer-todos"),
                Some(&t),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        assert_eq!(
            r.cuerpo["marcados"], 4,
            "el que espera confirmación no se marca"
        );
        assert_eq!(total("no_leidos=true").await["total"], 1);

        for (consulta, campo) in [
            ("tam=0", "tam"),
            ("tam=1000", "tam"),
            ("pagina=0", "pagina"),
        ] {
            let r = e
                .pedir(Method::GET, &format!("{AVISOS}?{consulta}"), Some(&t), None)
                .await;
            problema(
                &r,
                StatusCode::UNPROCESSABLE_ENTITY,
                "validacion",
                Some(campo),
            );
        }
        let largo = "a".repeat(200);
        let r = e
            .pedir(
                Method::GET,
                &format!("{AVISOS}?evento={largo}"),
                Some(&t),
                None,
            )
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("evento"),
        );
        let r = e
            .pedir(
                Method::GET,
                &format!("{AVISOS}?prioridad=urgente"),
                Some(&t),
                None,
            )
            .await;
        // Un parámetro de consulta no válido da 422 (ADR-0010, QA-18).
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
        assert_eq!(r.tipo(), "application/problem+json");
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// E. Permisos
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn nadie_toca_los_avisos_de_otro() {
    // T-NOTIF-E01: además del 404, el aviso ajeno no cambia.
    probar(async |e| {
        let raiz = e.raiz().await;
        let (ana, _) = repartidor(e, &raiz, "ana").await;
        let (_, t_luis) = repartidor(e, &raiz, "luis").await;
        let id = avisar(
            e,
            ana,
            &NuevoAviso::new("reparto.pedido_cancelado", "P-1")
                .critico()
                .con_confirmacion(),
        )
        .await;
        for (metodo, ruta) in [
            (Method::GET, format!("{AVISOS}/{id}")),
            (Method::POST, format!("{AVISOS}/{id}/leer")),
            (Method::POST, format!("{AVISOS}/{id}/confirmar")),
        ] {
            let r = e.pedir(metodo.clone(), &ruta, Some(&t_luis), None).await;
            problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
        }
        let r = e
            .pedir(
                Method::POST,
                &format!("{AVISOS}/leer-todos"),
                Some(&t_luis),
                None,
            )
            .await;
        assert_eq!(r.cuerpo["marcados"], 0, "{}", r.cuerpo);
        let (leido, confirmado): (bool, bool) = sqlx::query_as(
            "SELECT leida_en IS NOT NULL, confirmada_en IS NOT NULL \
             FROM notif_notificacion WHERE id = ?",
        )
        .bind(id)
        .fetch_one(&e.pool)
        .await
        .expect("aviso");
        assert!(!leido && !confirmado, "el aviso de Ana sigue igual");
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// G. Tiempo real
// ---------------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rnf12_el_aviso_llega_en_menos_de_un_segundo_y_solo_a_su_destinatario() {
    // T-NOTIF-G02 y T-NOTIF-G03
    probar(async |e| {
        let (direccion, bus) = servidor(e).await;
        let raiz = e.raiz().await;
        let (ana, t_ana) = repartidor(e, &raiz, "ana").await;
        let (_, t_luis) = repartidor(e, &raiz, "luis").await;
        let mut canal_ana = abrir(&direccion, &t_ana).await;
        let mut canal_luis = abrir(&direccion, &t_luis).await;

        let inicio = Instant::now();
        let id = avisar(
            e,
            ana,
            &NuevoAviso::new("reparto.pedido_cancelado", "P-1 cancelado")
                .critico()
                .con_confirmacion(),
        )
        .await;
        interfaz::anunciar(&bus, &[ana]);
        let m = esperar(&mut canal_ana, "notif", "aviso", Duration::from_secs(1))
            .await
            .expect("el aviso crítico llega en menos de 1 s");
        assert!(inicio.elapsed() < Duration::from_secs(1));
        assert_eq!(m["datos"]["id"], id.to_string());

        // Luis no recibe nada de Ana, ni con el anuncio ni con la comprobación periódica.
        let espera = api::eventos::COMPROBACION + Duration::from_secs(2);
        let (mensajes, cierre) = recibir(&mut canal_luis, espera).await;
        assert_eq!(cierre, None);
        assert!(
            mensajes
                .iter()
                .all(|m| m["tipo"] != "aviso" && m["datos"]["no_leidos"] != 1),
            "a Luis le ha llegado algo de Ana: {mensajes:?}"
        );
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lo_que_llega_con_el_canal_cerrado_se_recupera_con_el_listado() {
    // T-NOTIF-G05
    probar(async |e| {
        let (direccion, bus) = servidor(e).await;
        let raiz = e.raiz().await;
        let (ana, t_ana) = repartidor(e, &raiz, "ana").await;
        let canal = abrir(&direccion, &t_ana).await;
        drop(canal);

        let id = avisar(
            e,
            ana,
            &NuevoAviso::new("reparto.ruta_cambiada", "Ruta nueva").con_confirmacion(),
        )
        .await;
        interfaz::anunciar(&bus, &[ana]);

        // Al volver a conectar llega el resumen con el pendiente; el aviso, por el listado.
        let mut canal = conectar(&direccion, &t_ana).await;
        let m = esperar(&mut canal, "notif", "resumen", Duration::from_secs(5))
            .await
            .expect("resumen");
        assert_eq!(m["datos"]["no_leidos"], 1, "{m}");
        assert_eq!(m["datos"]["sin_confirmar"], 1, "{m}");
        assert_eq!(m["datos"]["ultimo_id"], id.to_string(), "{m}");
        let r = e
            .pedir(
                Method::GET,
                &format!("{AVISOS}?no_leidos=true"),
                Some(&t_ana),
                None,
            )
            .await;
        assert_eq!(r.cuerpo["total"], 1, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["datos"][0]["id"], id.to_string());
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn al_cerrar_sesion_o_dar_de_baja_el_canal_se_corta() {
    // T-NOTIF-G04: el corte llega en la revalidación (como mucho `REVALIDACION`).
    probar(async |e| {
        let (direccion, _) = servidor(e).await;
        let raiz = e.raiz().await;
        let (_, t_ana) = repartidor(e, &raiz, "ana").await;
        let (luis, t_luis) = repartidor(e, &raiz, "luis").await;
        let mut canal_ana = abrir(&direccion, &t_ana).await;
        let mut canal_luis = abrir(&direccion, &t_luis).await;

        let r = e
            .pedir(Method::DELETE, "/api/v1/ident/sesion", Some(&t_ana), None)
            .await;
        assert!(r.status.is_success(), "{}", r.cuerpo);
        let r = e
            .pedir(
                Method::DELETE,
                &format!("/api/v1/ident/usuarios/{luis}"),
                Some(&raiz),
                None,
            )
            .await;
        assert!(r.status.is_success(), "{}", r.cuerpo);

        let espera = api::eventos::REVALIDACION + Duration::from_secs(5);
        let (a, b) = tokio::join!(
            recibir(&mut canal_ana, espera),
            recibir(&mut canal_luis, espera)
        );
        assert_eq!(a.1, Some(api::eventos::CIERRE_SESION), "sesión cerrada");
        assert_eq!(b.1, Some(api::eventos::CIERRE_SESION), "cuenta de baja");
    })
    .await;
}
