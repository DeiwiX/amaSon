//! Servidor amaSón.
//!
//! Uso:
//! - `amason` (o `amason servir`): arranca la API y, si `docs` está activo, el servidor SFTP
//!   de documentos.
//! - `amason migrar`: aplica las migraciones pendientes y termina.
//! - `amason openapi`: escribe el contrato OpenAPI por la salida estándar.
//! - `amason alta-superadmin <correo> "<Nombre>"`: crea el primer superadministrador de una
//!   instalación nueva. La contraseña se lee de la entrada estándar, nunca de los argumentos.
//!
//! Con `AMASON_CONSOLA_TELNET=127.0.0.1:2323`, `servir` abre además la consola Telnet de
//! diagnóstico de solo lectura (ver `consola.rs`, RNF-17, PI-118).

mod consola;

use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;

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
    api::docs::fijar_almacen(docs::almacen::Almacen::new(
        cfg.directorio_documentos.clone(),
    ));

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

    let estado = EstadoApp {
        pool,
        eventos: BusEventos::new(256),
        modulos: Arc::new(modulos),
        cookies_seguras: cfg.entorno != Entorno::Desarrollo,
    };
    let oyente = tokio::net::TcpListener::bind(cfg.direccion)
        .await
        .map_err(|e| ErrorNucleo::NoDisponible(format!("puerto {}: {e}", cfg.direccion)))?;
    tracing::info!(direccion = %cfg.direccion, entorno = ?cfg.entorno, "servidor amaSón escuchando");

    // Con la dirección del cliente, para anotarla en la auditoría (RF-106) y para el límite de
    // peticiones por IP (QA-01, QA-02).
    let servicio = api::router_con_limites(estado, limites)
        .into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(oyente, servicio)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            tracing::info!("apagando servidor");
        })
        .await
        .map_err(|e| ErrorNucleo::Interno(e.to_string()))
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
        otra => Err(ErrorNucleo::validacion(
            "orden",
            format!("«{otra}» no existe; usa servir, migrar, openapi o alta-superadmin"),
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
