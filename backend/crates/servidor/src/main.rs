//! Servidor amaSón.
//!
//! Uso:
//! - `amason` (o `amason servir`): arranca la API y, si `docs` está activo, el servidor SFTP
//!   de documentos.
//! - `amason migrar`: aplica las migraciones pendientes y termina.
//! - `amason openapi`: escribe el contrato OpenAPI por la salida estándar.
//! - `amason alta-superadmin <correo> "<Nombre>"`: crea el primer superadministrador de una
//!   instalación nueva. La contraseña se lee de la entrada estándar, nunca de los argumentos.
//! - `amason correo`: hace una pasada de envío por SMTP y de recogida por POP3 o IMAP y termina
//!   (para probar la configuración `AMASON_SMTP_*`, `AMASON_POP3_*` y `AMASON_IMAP_*`). Con
//!   `servir`, la pasada se repite sola cada `AMASON_CORREO_INTERVALO` segundos. Con el módulo
//!   `notif` activo, la pasada envía también los avisos por correo a los clientes (ADR-0025).
//!
//! Con el módulo `correo` activo, `servir` abre además el servidor POP3 (127.0.0.1:1100) e IMAP
//! (127.0.0.1:1430) para que cada trabajador lea su buzón con su programa de correo
//! (`AMASON_BUZON_*`, ver `crates/pop3imap`).
//!
//! Con `AMASON_CONSOLA_TELNET=127.0.0.1:2323`, `servir` abre además la consola Telnet de
//! diagnóstico de solo lectura (ver `consola.rs`, RNF-17, PI-118).

mod consola;

use std::collections::HashSet;
use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use api::estado::{EstadoApp, InfoModulo, PoolBd};
use nucleo::config::{Configuracion, Entorno, FormatoRegistro};
use nucleo::eventos::BusEventos;
use nucleo::registro::{ModuloActivo, RegistroModulos};
use nucleo::{ErrorNucleo, Resultado, bd};
use tracing_subscriber::EnvFilter;

/// Registra los módulos compilados en el binario.
///
/// Cada módulo nuevo añade aquí una línea `registro.registrar(su_crate::ModuloXxx)?;`
/// (`cargo xtask nuevo-modulo` la escribe sola).
/// Que esté registrado no significa que esté activo: eso lo decide `AMASON_MODULOS`.
fn registrar_modulos() -> Resultado<RegistroModulos> {
    let mut registro = RegistroModulos::new();
    registro.registrar(ident::ModuloIdent)?;
    registro.registrar(docs::ModuloDocs)?;
    registro.registrar(terceros::ModuloTerceros)?;
    registro.registrar(puntos::ModuloPuntos)?;
    registro.registrar(correo::ModuloCorreo)?;
    registro.registrar(notif::ModuloNotif)?;
    registro.registrar(catalogo::ModuloCatalogo)?;
    registro.registrar(pedidos::ModuloPedidos)?;
    registro.registrar(almacen::ModuloAlmacen)?;
    registro.registrar(envios::ModuloEnvios)?;
    registro.registrar(marketplace::ModuloMarketplace)?;
    registro.registrar(rrhh::ModuloRrhh)?;
    registro.registrar(flota::ModuloFlota)?;
    registro.registrar(facturacion::ModuloFacturacion)?;
    registro.registrar(reparto::ModuloReparto)?;
    registro.registrar(compras::ModuloCompras)?;
    // xtask:modulos (no borrar: `cargo xtask nuevo-modulo` añade aquí los módulos nuevos)
    Ok(registro)
}

fn iniciar_registro(formato: FormatoRegistro) {
    let filtro = EnvFilter::try_from_env("AMASON_REGISTRO_NIVEL")
        .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn"));
    let base = tracing_subscriber::fmt().with_env_filter(filtro);
    match formato {
        FormatoRegistro::Json => base.json().init(),
        FormatoRegistro::Texto => base.init(),
    }
}

async fn preparar_bd(
    cfg: &Configuracion,
    registro: &RegistroModulos,
    activos: &[ModuloActivo],
) -> Resultado<PoolBd> {
    let pool = bd::crear_pool(&cfg.bd)?;
    if cfg.migrar_al_arrancar {
        match bd::migrar(&pool, activos).await {
            Ok(()) => bd::guardar_estado_modulos(&pool, &registro.registrados(), activos).await?,
            Err(ErrorNucleo::NoDisponible(que)) => {
                tracing::warn!(%que, "BD no disponible al arrancar; migraciones pendientes");
            }
            Err(e) => return Err(e),
        }
    }
    Ok(pool)
}

async fn servir(cfg: Configuracion) -> Resultado<()> {
    let registro = registrar_modulos()?;
    let activos = registro.resolver(&cfg.modulos_activos)?;
    let pool = preparar_bd(&cfg, &registro, &activos).await?;
    // Sesiones y permisos recordados unos segundos: menos viajes a la BD remota (RNF-03, RNF-18).
    // Se olvidan en cuanto cambia algo de identidad (P-21).
    ident::cache::activar(pool.clone());
    // Una sola persona por cuenta (RNF-05): un segundo equipo no entra mientras la sesión se use.
    ident::servicio::encender_sesion_unica();

    let modulos: Vec<InfoModulo> = activos
        .iter()
        .map(|a| InfoModulo {
            codigo: a.descriptor.codigo.into(),
            nombre: a.descriptor.nombre.into(),
            version: a.descriptor.version.to_string(),
        })
        .collect();
    tracing::info!(
        modulos = ?modulos.iter().map(|m| m.codigo.as_str()).collect::<Vec<_>>(),
        "módulos activos"
    );

    let limites = api::LimitesPeticiones::new(&cfg.limites);
    tracing::info!(limites = ?cfg.limites, "límites de peticiones por IP");
    // Ficheros de la gestión documental (provisional en disco hasta MinIO, D-08).
    let almacen = docs::almacen::Almacen::new(cfg.directorio_documentos.clone());
    api::docs::fijar_almacen(almacen.clone());
    if cfg.modulos_activos.iter().any(|m| m == correo::CODIGO) {
        let externo = CorreoExterno::new(&cfg, pool.clone(), almacen)?;
        if externo.configurado() {
            tokio::spawn(externo.repetir(cfg.correo_externo.intervalo_segundos));
        } else {
            tracing::info!(
                "sin AMASON_SMTP_SERVIDOR, AMASON_POP3_SERVIDOR ni AMASON_IMAP_SERVIDOR: el correo con el exterior sigue simulado (PI-86)"
            );
        }
    }

    // Avisos por correo real a clientes y comercios dados de alta: confirmación con factura y
    // momentos clave del envío (PI-86 y RN-20, decisión del 17 dic 2026; ADR-0025).
    if let Some(avisos) = avisos_por_correo(&cfg, pool.clone())? {
        tokio::spawn(repetir_avisos_por_correo(
            avisos,
            cfg.correo_externo.intervalo_segundos,
        ));
    } else if cfg.modulos_activos.iter().any(|m| m == notif::CODIGO) {
        tracing::info!(
            "sin AMASON_SMTP_SERVIDOR: los avisos a clientes se quedan en la campana y su correo espera en la cola"
        );
    }

    // El correo entre trabajadores enviado desde la aplicación viaja por el SMTP propio
    // (decisión del 16 dic 2026, `correo::interna`).
    let mut correo_interno = None;
    if cfg.modulos_activos.iter().any(|m| m == correo::CODIGO) {
        correo_interno = arrancar_buzones(&cfg, pool.clone()).await?;
        match &correo_interno {
            Some(entrega) => {
                tracing::info!(smtp = %entrega.direccion(), "el correo interno de la aplicación se entrega por el SMTP propio");
                let servicio = correo::servicio::ServicioCorreo::new(pool.clone())
                    .con_entrega_interna(Some(entrega.clone()));
                tokio::spawn(repetir_entrega_interna(servicio));
            }
            None => tracing::warn!(
                "sin el SMTP propio (AMASON_BUZON_SMTP): el correo interno de la aplicación se deja directamente en los buzones"
            ),
        }
    }

    // Acceso SFTP a la gestión documental (RF-141, PI-117), con las mismas reglas que la API.
    let sftp_activo = modulos.iter().any(|m| m.codigo == "docs");
    if let (true, Some(direccion)) = (sftp_activo, cfg.sftp_direccion) {
        let clave = sftp::clave_del_servidor(&cfg.sftp_clave_host)?;
        let oyente_sftp = tokio::net::TcpListener::bind(direccion)
            .await
            .map_err(|e| ErrorNucleo::NoDisponible(format!("puerto SFTP {direccion}: {e}")))?;
        tracing::info!(%direccion, "servidor SFTP de documentos escuchando");
        let servidor = sftp::ServidorSftp::new(
            pool.clone(),
            docs::almacen::Almacen::new(cfg.directorio_documentos.clone()),
        );
        tokio::spawn(async move {
            if let Err(e) = servidor
                .servir(oyente_sftp, sftp::configuracion(clave))
                .await
            {
                tracing::error!(error = %e, "el servidor SFTP se ha detenido");
            }
        });
    }
    if let Some(dir) = cfg.consola_telnet {
        let oyente = tokio::net::TcpListener::bind(dir)
            .await
            .map_err(|e| ErrorNucleo::NoDisponible(format!("consola Telnet {dir}: {e}")))?;
        let info = consola::InfoConsola {
            version: env!("CARGO_PKG_VERSION"),
            entorno: format!("{:?}", cfg.entorno).to_lowercase(),
            modulos: modulos.iter().map(|m| m.codigo.clone()).collect(),
            inicio: std::time::Instant::now(),
        };
        tokio::spawn(consola::atender(oyente, Arc::new(info), pool.clone()));
        tracing::info!(direccion = %dir, "consola Telnet de diagnóstico (solo lectura) escuchando");
    }

    let eventos = BusEventos::new(256);
    // Aviso a Logística de las próximas revisiones e ITV de la flota (RF-137).
    if cfg.modulos_activos.iter().any(|m| m == flota::CODIGO) {
        tokio::spawn(repetir_avisos_flota(
            flota::servicio::ServicioFlota::new(pool.clone()),
            eventos.clone(),
        ));
    }
    // El reparto anula la parada de una orden cancelada y avisa al repartidor (RF-55, RF-74,
    // ADR-0023) y mete en las rutas del día las que Almacén prepara a mano: escucha los sucesos
    // `envios.orden_cancelada` y `envios.orden_preparada` del bus.
    if cfg.modulos_activos.iter().any(|m| m == reparto::CODIGO) {
        tokio::spawn(atender_cancelaciones(
            reparto::servicio::ServicioReparto::new(pool.clone()),
            eventos.clone(),
        ));
    }
    // Simulador del mundo físico del reparto (ADR-0023): solo con `AMASON_SIMULADOR=si` y el
    // reparto activo; aun así arranca apagado y se enciende desde «Tráfico» (`simulador.activo`).
    if cfg.simulador {
        if cfg.modulos_activos.iter().any(|m| m == reparto::CODIGO) {
            tokio::spawn(simulador::ejecutar(pool.clone(), eventos.clone()));
            tracing::info!("simulador del reparto disponible (apagado hasta que se encienda)");
        } else {
            tracing::warn!("AMASON_SIMULADOR=si sin el módulo reparto activo: no se arranca");
        }
    }
    // El estado de los pedidos del Marketplace sigue al de su envío (PI-12, ADR-0023); al
    // arrancar se ponen al día los que se quedaron atrás (pedidos anteriores o avisos perdidos).
    if ["marketplace", "envios"]
        .iter()
        .all(|m| cfg.modulos_activos.iter().any(|a| a == m))
    {
        let servicio = marketplace::servicio::ServicioMarketplace::new(pool.clone());
        tokio::spawn(async move {
            match servicio.poner_al_dia_estados_de_pedidos().await {
                Ok(0) => {}
                Ok(n) => {
                    tracing::info!(pedidos = n, "estado de pedidos puesto al día con su envío")
                }
                Err(e) => {
                    tracing::warn!(error = %e, "no se pudo poner al día el estado de los pedidos")
                }
            }
        });
    }
    // Borradores de compra para los pedidos de venta sin existencias (PI-99, HU-49).
    if cfg.modulos_activos.iter().any(|m| m == compras::CODIGO) {
        tokio::spawn(repetir_reposicion_compras(
            compras::servicio::ServicioCompras::new(pool.clone()),
        ));
    }
    // Facturas de los clientes con pago periódico al vencer su periodo (RF-123, PI-66, PI-103).
    if cfg.modulos_activos.iter().any(|m| m == facturacion::CODIGO) {
        tokio::spawn(repetir_cierre_facturacion(
            facturacion::servicio::ServicioFacturacion::new(pool.clone()),
        ));
    }
    // Avisos de Logística al Marketplace por HTTP firmado (RF-144, ADR-0018, [PROVISIONAL ·
    // PI-122]). Sin clave configurada, una al azar: vale porque emisor y receptor son este mismo
    // servidor. Sin dirección, la de este servidor si el Marketplace está activo.
    let secreto = match &cfg.avisos_logistica.secreto {
        Some(s) => s.as_bytes().to_vec(),
        None => api::avisos_logistica::secreto_al_azar(),
    };
    let secreto = api::avisos_logistica::fijar_secreto(&secreto).to_vec();
    let url_avisos = match cfg.avisos_logistica.url.as_deref() {
        Some("no") => None,
        Some(u) => Some(u.to_string()),
        None if cfg.modulos_activos.iter().any(|m| m == "marketplace") => {
            let ip = if cfg.direccion.ip().is_unspecified() {
                std::net::IpAddr::from([127, 0, 0, 1])
            } else {
                cfg.direccion.ip()
            };
            Some(format!(
                "http://{}{}",
                SocketAddr::new(ip, cfg.direccion.port()),
                api::avisos_logistica::RUTA_RECEPTOR
            ))
        }
        None => None,
    };
    let envios_activo = cfg.modulos_activos.iter().any(|m| m == "envios");
    match (envios_activo, url_avisos) {
        (true, Some(url)) => match api::avisos_logistica::Destino::desde_url(&url) {
            Some(destino) => {
                tokio::spawn(api::avisos_logistica::repartir(
                    pool.clone(),
                    destino,
                    secreto,
                    std::time::Duration::from_secs(cfg.avisos_logistica.intervalo_segundos),
                ));
            }
            None => {
                tracing::warn!(%url, "AMASON_AVISOS_LOGISTICA_URL no es una dirección http:// válida")
            }
        },
        (true, None) => tracing::info!(
            "avisos de Logística sin destino: se guardan y saldrán cuando haya Marketplace (PI-122)"
        ),
        _ => {}
    }

    let estado = EstadoApp {
        pool,
        eventos,
        modulos: Arc::new(modulos),
        cookies_seguras: cfg.entorno != Entorno::Desarrollo,
        correo_publico: cuenta_publica(&cfg)?,
        correo_interno,
    };
    let oyente = tokio::net::TcpListener::bind(cfg.direccion)
        .await
        .map_err(|e| ErrorNucleo::NoDisponible(format!("puerto {}: {e}", cfg.direccion)))?;
    tracing::info!(direccion = %cfg.direccion, entorno = ?cfg.entorno, "servidor amaSón escuchando");

    // Con la dirección del cliente, para anotarla en la auditoría (RF-106) y para el límite de
    // peticiones por IP (QA-01, QA-02).
    // Con la versión nueva de la app de escritorio conectada (ADR-0019).
    let mut router = api::router_completo(
        estado,
        limites,
        Some(cfg.directorio_actualizaciones.clone()),
    );
    // Aplicaciones Tauri y ejecutable web, que llaman desde otro origen (ADR-0014).
    if let Some(cors) = api::cors::capa(&cfg.cors_origenes) {
        tracing::info!(
            origenes = cfg.cors_origenes.len(),
            "CORS activo para las aplicaciones"
        );
        // CORS responde a las peticiones previas sin pasar por las capas de la API.
        router = api::rutas::con_cabeceras_de_seguridad(router.layer(cors));
    }
    let servicio = router.into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(oyente, servicio)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            tracing::info!("apagando servidor");
        })
        .await
        .map_err(|e| ErrorNucleo::Interno(e.to_string()))
}

/// Nombres y direcciones con los que los demás equipos de la red local llegan a este: el nombre
/// del equipo (también con `.local`), `localhost`, 127.0.0.1 y la IP de la red local, si se sabe.
/// Van en el certificado propio del correo.
fn nombres_del_equipo() -> Vec<String> {
    let mut nombres = Vec::new();
    if let Some(nombre) = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .map(|n| n.trim().to_lowercase())
        .filter(|n| !n.is_empty())
    {
        nombres.push(format!("{nombre}.local"));
        nombres.push(nombre);
    }
    nombres.push("localhost".to_string());
    nombres.push("127.0.0.1".to_string());
    // La IP de la interfaz por la que se sale a la red local. Con UDP, «conectar» no envía nada.
    if let Ok(ip) = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| {
        s.connect("192.168.255.255:9")?;
        s.local_addr()
    }) {
        if !ip.ip().is_loopback() && !ip.ip().is_unspecified() {
            nombres.push(ip.ip().to_string());
        }
    }
    nombres
}

/// Servidor POP3 e IMAP para que los trabajadores lean su buzón con su programa de correo
/// (RNF-17). Un puerto que no se puede abrir (ocupado por otro programa) se avisa en el
/// registro, sin parar el resto del servidor.
///
/// Devuelve la entrega por SMTP del correo de la aplicación si el SMTP sin TLS directo
/// (`AMASON_BUZON_SMTP`) ha quedado escuchando.
async fn arrancar_buzones(
    cfg: &Configuracion,
    pool: PoolBd,
) -> Resultado<Option<Arc<correo::interna::EntregaInterna>>> {
    let b = &cfg.buzones;
    let tls = match &b.tls {
        Some((certificado, clave)) => {
            if pop3imap::crear_certificado_si_falta(certificado, clave, &nombres_del_equipo())? {
                tracing::warn!(
                    certificado = %certificado.display(),
                    "creado un certificado propio para el correo: cada programa de correo lo acepta una vez como excepción"
                );
            }
            Some(pop3imap::cargar_tls(certificado, clave)?)
        }
        None => None,
    };
    let almacen = docs::almacen::Almacen::new(cfg.directorio_documentos.clone());
    let clave = correo::interna::ClaveEntrega::nueva()?;
    let servidor =
        pop3imap::ServidorBuzones::new(pool, almacen.clone(), tls).con_entrega(clave.clone());
    let mut entrega = None;
    use pop3imap::Protocolo::{Imap, Pop3, Smtp};
    for (direccion, protocolo, tls_directo) in [
        (b.pop3, Pop3, false),
        (b.imap, Imap, false),
        (b.smtp, Smtp, false),
        (b.pop3s, Pop3, true),
        (b.imaps, Imap, true),
        (b.smtps, Smtp, true),
    ] {
        let Some(direccion) = direccion else { continue };
        match tokio::net::TcpListener::bind(direccion).await {
            Ok(oyente) => {
                tracing::info!(%direccion, ?protocolo, tls_directo, "buzones para programas de correo escuchando");
                if protocolo == Smtp && !tls_directo {
                    let local = oyente.local_addr().unwrap_or(direccion);
                    entrega = Some(Arc::new(correo::interna::EntregaInterna::new(
                        local,
                        &clave,
                        almacen.clone(),
                    )));
                }
                tokio::spawn(servidor.clone().servir(oyente, protocolo, tls_directo));
            }
            Err(e) => {
                tracing::warn!(%direccion, ?protocolo, error = %e, "no se pudo abrir el puerto de los buzones")
            }
        }
    }
    Ok(entrega)
}

/// Cada cuánto se reintenta la entrega del correo interno que no salió al enviarlo.
const INTERVALO_ENTREGA_INTERNA: Duration = Duration::from_secs(30);

/// Reintenta cada poco la entrega por SMTP del correo interno que se quedó en la cola (por
/// ejemplo, si se envió mientras el SMTP propio aún arrancaba). Nada se pierde (RNF-08).
async fn repetir_entrega_interna(servicio: correo::servicio::ServicioCorreo) {
    let mut reloj = tokio::time::interval(INTERVALO_ENTREGA_INTERNA);
    reloj.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        reloj.tick().await;
        match servicio.entregar_cola_interna().await {
            Ok(r) if r == Default::default() => {}
            Ok(r) => tracing::info!(resumen = ?r, "cola de entrega interna por SMTP"),
            Err(e) => tracing::warn!(error = %e, "fallo al entregar la cola interna por SMTP"),
        }
    }
}

/// Cada cuánto se comprueba si toca avisar de una revisión o una ITV (RF-137). El aviso se deja
/// una sola vez por fecha, así que basta con mirarlo de vez en cuando.
const INTERVALO_AVISOS_FLOTA: Duration = Duration::from_secs(60 * 60);

/// Deja los avisos de revisión e ITV que tocan hoy y los anuncia por el canal de eventos.
async fn repetir_avisos_flota(servicio: flota::servicio::ServicioFlota, eventos: BusEventos) {
    let mut reloj = tokio::time::interval(INTERVALO_AVISOS_FLOTA);
    reloj.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        reloj.tick().await;
        match servicio.avisar_mantenimientos_hoy().await {
            Ok(avisados) if avisados.is_empty() => {}
            Ok(avisados) => {
                tracing::info!(
                    usuarios = avisados.len(),
                    "avisos de revisión e ITV de la flota"
                );
                notif::interfaz::anunciar(&eventos, &avisados);
            }
            Err(e) => {
                tracing::warn!(error = %e, "fallo al avisar de las revisiones e ITV de la flota")
            }
        }
    }
}

/// Atiende las cancelaciones de órdenes que publica `envios`: anula su parada, recalcula la ruta
/// y avisa al repartidor (RF-55, RF-74, ADR-0023). Si se pierde un suceso (bus lleno), la
/// cancelación sigue guardada y la parada se queda sin entregar al cerrar la ruta (RNF-08).
async fn atender_cancelaciones(servicio: reparto::servicio::ServicioReparto, eventos: BusEventos) {
    let mut rx = eventos.suscribir();
    loop {
        match rx.recv().await {
            Ok(e)
                if e.modulo == envios::CODIGO
                    && e.tipo == envios::interfaz::SUCESO_ORDEN_CANCELADA =>
            {
                let Some(orden_id) = e.datos.get("orden_id").and_then(|v| v.as_u64()) else {
                    continue;
                };
                match servicio.atender_cancelacion(orden_id).await {
                    Ok(avisados) => notif::interfaz::anunciar(&eventos, &avisados),
                    Err(error) => {
                        tracing::warn!(%error, orden_id, "fallo al anular la parada de una orden cancelada")
                    }
                }
            }
            // Almacén ha preparado una orden a mano: si el día ya está planificado, entra en las
            // rutas en marcha como haría con el simulador (ADR-0023, RF-37).
            Ok(e)
                if e.modulo == envios::CODIGO
                    && e.tipo == envios::interfaz::SUCESO_ORDEN_PREPARADA =>
            {
                let Some(orden_id) = e.datos.get("orden_id").and_then(|v| v.as_u64()) else {
                    continue;
                };
                let hoy = simulador::agenda::hoy();
                if let Err(error) = servicio.atender_preparada(orden_id, hoy).await {
                    tracing::warn!(%error, orden_id, "fallo al meter en ruta una orden preparada")
                }
            }
            Ok(_) => {}
            Err(tokio::sync::broadcast::error::RecvError::Lagged(perdidos)) => {
                tracing::warn!(perdidos, "el reparto se ha perdido sucesos del bus")
            }
            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
        }
    }
}

/// Cada cuánto se mira si algún cliente con pago periódico tiene el periodo vencido. Un periodo
/// ya facturado no se vuelve a facturar, así que repetirlo no duplica nada.
const INTERVALO_CIERRE_FACTURACION: Duration = Duration::from_secs(60 * 60);

/// Emite las facturas de los periodos vencidos (mes, bimestre o trimestre; RF-123, PI-66).
async fn repetir_cierre_facturacion(servicio: facturacion::servicio::ServicioFacturacion) {
    let mut reloj = tokio::time::interval(INTERVALO_CIERRE_FACTURACION);
    reloj.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        reloj.tick().await;
        match servicio.cerrar_periodos_hoy().await {
            Ok(r) => {
                if !r.emitidas.is_empty() {
                    tracing::info!(facturas = r.emitidas.len(), "facturas de periodo emitidas");
                }
                for (cliente, error) in r.errores {
                    tracing::warn!(cliente, error = %error, "no se pudo facturar el periodo");
                }
            }
            Err(e) => tracing::warn!(error = %e, "fallo al cerrar los periodos de facturación"),
        }
    }
}

/// Revisa cada `compras.reposicion_intervalo_min` minutos los pedidos de venta sin existencias
/// y crea sus borradores de compra si `compras.reposicion_activa = si` (PI-99). El intervalo se
/// vuelve a leer en cada vuelta, así que cambiarlo no exige reiniciar. Repetirlo no duplica.
async fn repetir_reposicion_compras(servicio: compras::servicio::ServicioCompras) {
    loop {
        let espera = servicio
            .intervalo_reposicion()
            .await
            .unwrap_or(Duration::from_secs(5 * 60));
        tokio::time::sleep(espera).await;
        match servicio.revisar_reposicion_programada().await {
            Ok(Some(r)) if !r.creados.is_empty() || !r.sin_proveedor.is_empty() => {
                tracing::info!(
                    borradores = r.creados.len(),
                    sin_proveedor = r.sin_proveedor.len(),
                    "pedidos de venta sin existencias revisados"
                );
            }
            Ok(_) => {}
            Err(e) => tracing::warn!(error = %e, "fallo al revisar los pedidos sin existencias"),
        }
    }
}

/// Cuenta real por la que entra y sale el correo de fuera (`AMASON_CORREO_CUENTA`), si la hay.
fn cuenta_publica(cfg: &Configuracion) -> Resultado<Option<Arc<correo::publica::CuentaPublica>>> {
    cfg.correo_externo
        .cuenta
        .as_deref()
        .map(|c| {
            correo::publica::CuentaPublica::new(c, cfg.correo_externo.general.as_deref())
                .map(Arc::new)
        })
        .transpose()
}

/// Envío por SMTP y recogida por POP3 o IMAP del correo con el exterior (módulo `correo`).
struct CorreoExterno {
    servicio: correo::servicio::ServicioCorreo,
    smtp: Option<correo::salida::EnviadorSmtp>,
    pop3: Option<nucleo::config::ConfigServidorCorreo>,
    imap: Option<nucleo::config::ConfigServidorCorreo>,
    imap_carpeta: String,
    almacen: docs::almacen::Almacen,
    /// Correos que se dejan en el servidor POP3 o IMAP, para no descargarlos en cada pasada.
    vistos: HashSet<String>,
}

impl CorreoExterno {
    fn new(cfg: &Configuracion, pool: PoolBd, almacen: docs::almacen::Almacen) -> Resultado<Self> {
        let smtp = match &cfg.correo_externo.smtp {
            Some(c) => Some(correo::salida::EnviadorSmtp::new(c)?),
            None => None,
        };
        tracing::info!(
            smtp = ?cfg.correo_externo.smtp,
            pop3 = ?cfg.correo_externo.pop3,
            imap = ?cfg.correo_externo.imap,
            cuenta = ?cfg.correo_externo.cuenta,
            "correo con el exterior"
        );
        Ok(Self {
            servicio: correo::servicio::ServicioCorreo::new(pool)
                .con_cuenta_publica(cuenta_publica(cfg)?),
            smtp,
            pop3: cfg.correo_externo.pop3.clone(),
            imap: cfg.correo_externo.imap.clone(),
            imap_carpeta: cfg.correo_externo.imap_carpeta.clone(),
            almacen,
            vistos: HashSet::new(),
        })
    }

    fn configurado(&self) -> bool {
        self.smtp.is_some() || self.pop3.is_some() || self.imap.is_some()
    }

    /// Una pasada: primero envía la cola y luego recoge. Un fallo de uno no impide el otro.
    async fn pasada(&mut self) -> Resultado<()> {
        let mut fallo = None;
        if let Some(smtp) = &self.smtp {
            match self.servicio.enviar_cola(smtp, &self.almacen).await {
                Ok(r) if r == Default::default() => {}
                Ok(r) => tracing::info!(resumen = ?r, "cola de salida SMTP"),
                Err(e) => {
                    tracing::warn!(error = %e, "fallo al enviar la cola por SMTP");
                    fallo = Some(e);
                }
            }
        }
        if let Some(pop3) = &self.pop3 {
            match self
                .servicio
                .recoger_pop3(pop3, &self.almacen, &mut self.vistos)
                .await
            {
                Ok(r) if r.recogidos == 0 => {}
                Ok(r) => tracing::info!(resumen = ?r, "correo recogido por POP3"),
                Err(e) => {
                    tracing::warn!(error = %e, "fallo al recoger el correo por POP3");
                    fallo = Some(e);
                }
            }
        }
        if let Some(imap) = &self.imap {
            // Varias carpetas separadas por comas (por ejemplo «INBOX,[Gmail]/Spam»): el filtro de
            // amaSón (RF-99) decide luego qué es spam, no el del proveedor.
            let carpetas: Vec<String> = self
                .imap_carpeta
                .split(',')
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .map(str::to_string)
                .collect();
            for carpeta in carpetas {
                match self
                    .servicio
                    .recoger_imap(imap, &carpeta, &self.almacen, &mut self.vistos)
                    .await
                {
                    Ok(r) if r.recogidos == 0 => {}
                    Ok(r) => tracing::info!(resumen = ?r, %carpeta, "correo recogido por IMAP"),
                    Err(e) => {
                        tracing::warn!(error = %e, %carpeta, "fallo al recoger el correo por IMAP");
                        fallo = Some(e);
                    }
                }
            }
        }
        fallo.map_or(Ok(()), Err)
    }

    async fn repetir(mut self, segundos: u64) {
        let mut reloj = tokio::time::interval(Duration::from_secs(segundos));
        reloj.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            reloj.tick().await;
            let _ = self.pasada().await;
        }
    }
}

/// Envío de los avisos por correo (módulo `notif`), si el módulo está activo y hay SMTP.
type AvisosPorCorreo = (
    notif::servicio::ServicioNotif,
    notif::correo::EnviadorAvisos,
);

fn avisos_por_correo(cfg: &Configuracion, pool: PoolBd) -> Resultado<Option<AvisosPorCorreo>> {
    if !cfg.modulos_activos.iter().any(|m| m == notif::CODIGO) {
        return Ok(None);
    }
    let Some(smtp) = &cfg.correo_externo.smtp else {
        return Ok(None);
    };
    let enviador = notif::correo::EnviadorAvisos::new(smtp, cfg.correo_externo.cuenta.as_deref())?;
    Ok(Some((notif::servicio::ServicioNotif::new(pool), enviador)))
}

/// Una pasada por la cola de avisos por correo.
async fn pasada_avisos_por_correo((servicio, enviador): &AvisosPorCorreo) -> Resultado<()> {
    match servicio.enviar_correos(enviador).await {
        Ok(r) if r == Default::default() => Ok(()),
        Ok(r) => {
            tracing::info!(resumen = ?r, "avisos enviados por correo");
            Ok(())
        }
        Err(e) => {
            tracing::warn!(error = %e, "fallo al enviar los avisos por correo");
            Err(e)
        }
    }
}

async fn repetir_avisos_por_correo(avisos: AvisosPorCorreo, segundos: u64) {
    let mut reloj = tokio::time::interval(Duration::from_secs(segundos));
    reloj.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        reloj.tick().await;
        let _ = pasada_avisos_por_correo(&avisos).await;
    }
}

/// Orden `amason correo`: una pasada de envío y recogida, y de los avisos por correo.
async fn correo_una_vez(cfg: Configuracion) -> Resultado<()> {
    let pool = bd::crear_pool(&cfg.bd)?;
    let almacen = docs::almacen::Almacen::new(cfg.directorio_documentos.clone());
    let mut externo = CorreoExterno::new(&cfg, pool.clone(), almacen)?;
    if !externo.configurado() {
        return Err(ErrorNucleo::validacion(
            "AMASON_SMTP_SERVIDOR",
            "configura AMASON_SMTP_SERVIDOR, AMASON_POP3_SERVIDOR o AMASON_IMAP_SERVIDOR (ver .env.example)",
        ));
    }
    let resultado = externo.pasada().await;
    if let Some(avisos) = avisos_por_correo(&cfg, pool)? {
        pasada_avisos_por_correo(&avisos).await?;
    }
    resultado?;
    println!("Pasada de correo hecha (detalle en el registro).");
    Ok(())
}

async fn migrar(cfg: Configuracion) -> Resultado<()> {
    let registro = registrar_modulos()?;
    let activos = registro.resolver(&cfg.modulos_activos)?;
    let pool = bd::crear_pool(&cfg.bd)?;
    bd::migrar(&pool, &activos).await?;
    bd::guardar_estado_modulos(&pool, &registro.registrados(), &activos).await
}

/// Crea el primer superadministrador. La contraseña llega por la entrada estándar para que no
/// quede en el historial de la terminal ni en la lista de procesos.
async fn alta_superadmin(cfg: Configuracion, args: &[String]) -> Resultado<()> {
    let [login, nombre] = args else {
        return Err(ErrorNucleo::validacion(
            "orden",
            "uso: amason alta-superadmin <correo> \"<Nombre>\" (la contraseña, por la entrada estándar)",
        ));
    };
    if !cfg.modulos_activos.iter().any(|m| m == ident::CODIGO) {
        return Err(ErrorNucleo::validacion(
            "AMASON_MODULOS",
            "el módulo ident debe estar activo",
        ));
    }
    eprintln!("Contraseña inicial (tendrá que cambiarla al entrar):");
    let mut clave = String::new();
    std::io::stdin()
        .read_line(&mut clave)
        .map_err(|e| ErrorNucleo::validacion("contrasena", e.to_string()))?;
    let clave = clave.trim_end_matches(['\r', '\n']);
    let pool = bd::crear_pool(&cfg.bd)?;
    let id = ident::servicio::ServicioIdent::new(pool)
        .crear_primer_superadministrador(login, nombre, clave)
        .await?;
    println!("Superadministrador creado con el identificador {id}.");
    Ok(())
}

async fn ejecutar(orden: &str, args: &[String]) -> Resultado<()> {
    if orden == "openapi" {
        print!("{}", api::openapi::json());
        return Ok(());
    }
    // Carga `.env` si existe (desarrollo local). Las variables ya definidas tienen prioridad.
    let _ = dotenvy::dotenv();
    let cfg = Configuracion::desde_entorno()?;
    iniciar_registro(cfg.formato_registro);
    match orden {
        "servir" => servir(cfg).await,
        "migrar" => migrar(cfg).await,
        "alta-superadmin" => alta_superadmin(cfg, args).await,
        "correo" => correo_una_vez(cfg).await,
        otra => Err(ErrorNucleo::validacion(
            "orden",
            format!("«{otra}» no existe; usa servir, migrar, openapi, alta-superadmin o correo"),
        )),
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let orden = std::env::args().nth(1).unwrap_or_else(|| "servir".into());
    let args: Vec<String> = std::env::args().skip(2).collect();
    match ejecutar(&orden, &args).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // Los errores de configuración se muestran completos; el detalle interno, también,
            // porque esto solo lo ve quien arranca el servidor.
            let detalle = match &e {
                ErrorNucleo::Interno(d) => d.clone(),
                otro => otro.to_string(),
            };
            eprintln!("amason: {detalle}");
            ExitCode::FAILURE
        }
    }
}
