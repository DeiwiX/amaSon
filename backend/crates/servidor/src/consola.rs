//! Consola Telnet de diagnóstico, de solo lectura (RNF-17). PI-118.
//!
//! Telnet no cifra, así que la consola está acotada para que no pueda filtrar nada:
//! - desactivada por defecto; se activa con `AMASON_CONSOLA_TELNET=127.0.0.1:2323`;
//! - la configuración solo admite direcciones del propio equipo (127.0.0.1 o ::1);
//! - no pide contraseñas ni muestra datos personales o de negocio: versión, entorno, módulos
//!   activos, tiempo en marcha y si la base de datos responde;
//! - ninguna orden cambia nada;
//! - como mucho [`MAX_CONEXIONES`] a la vez, líneas de [`MAX_LINEA`] bytes y desconexión tras
//!   [`INACTIVIDAD`] sin escribir.
//!
//! Uso: `telnet 127.0.0.1 2323` en el mismo equipo que el servidor y, dentro, `ayuda`.
//! Los textos son de administración del servidor, como los de la línea de órdenes de `main.rs`;
//! no son pantallas de la aplicación y por eso no pasan por los contenidos de RF-139.

use std::sync::Arc;
use std::time::{Duration, Instant};

use api::estado::PoolBd;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;

/// Conexiones simultáneas admitidas (RNF-03: la consola no debe restar recursos a la API).
pub const MAX_CONEXIONES: usize = 4;
/// Longitud máxima de una orden, en bytes.
pub const MAX_LINEA: usize = 256;
/// Tiempo sin escribir tras el que se cierra la conexión.
pub const INACTIVIDAD: Duration = Duration::from_secs(300);
/// Tiempo máximo para comprobar la base de datos.
const ESPERA_BD: Duration = Duration::from_secs(3);

const AYUDA: &str = "Órdenes (todas de solo lectura):\r\n\
  ayuda     esta lista\r\n\
  estado    versión, entorno, módulos activos y tiempo en marcha\r\n\
  modulos   módulos activos\r\n\
  bd        comprueba si la base de datos responde\r\n\
  salir     cierra la conexión\r\n";

/// Lo que la consola puede mostrar. Nada de esto es un dato personal ni de negocio.
#[derive(Debug, Clone)]
pub struct InfoConsola {
    pub version: &'static str,
    pub entorno: String,
    pub modulos: Vec<String>,
    pub inicio: Instant,
}

/// Órdenes que entiende la consola.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Orden {
    Ayuda,
    Estado,
    Modulos,
    Bd,
    Salir,
    Vacia,
    Desconocida(String),
}

impl Orden {
    pub fn interpretar(linea: &str) -> Self {
        let t = linea.trim().to_lowercase();
        match t.as_str() {
            "" => Orden::Vacia,
            "ayuda" | "help" | "?" => Orden::Ayuda,
            "estado" => Orden::Estado,
            "modulos" | "módulos" => Orden::Modulos,
            "bd" => Orden::Bd,
            "salir" | "exit" | "quit" => Orden::Salir,
            _ => Orden::Desconocida(t.chars().take(40).collect()),
        }
    }
}

/// Quita del flujo de entrada las secuencias de negociación de Telnet (RFC 854): `IAC` seguido de
/// una orden, de una opción o de una subnegociación hasta `IAC SE`. La consola no negocia nada:
/// funciona en el modo de línea por defecto de cualquier cliente.
#[derive(Debug, Default)]
pub struct FiltroTelnet {
    estado: EstadoFiltro,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum EstadoFiltro {
    #[default]
    Normal,
    Iac,
    Opcion,
    Sub,
    SubIac,
}

const IAC: u8 = 255;
const SB: u8 = 250;
const SE: u8 = 240;

impl FiltroTelnet {
    /// Devuelve el byte si es un dato y `None` si forma parte de una secuencia de control.
    pub fn filtrar(&mut self, b: u8) -> Option<u8> {
        use EstadoFiltro::*;
        let (siguiente, dato) = match (self.estado, b) {
            (Normal, IAC) => (Iac, None),
            (Normal, b) => (Normal, Some(b)),
            (Iac, IAC) => (Normal, Some(IAC)),
            (Iac, 251..=254) => (Opcion, None),
            (Iac, SB) => (Sub, None),
            (Iac, _) | (Opcion, _) => (Normal, None),
            (Sub, IAC) => (SubIac, None),
            (Sub, _) => (Sub, None),
            (SubIac, SE) => (Normal, None),
            (SubIac, _) => (Sub, None),
        };
        self.estado = siguiente;
        dato
    }
}

fn duracion_legible(d: Duration) -> String {
    let s = d.as_secs();
    format!(
        "{} d {:02}:{:02}:{:02}",
        s / 86_400,
        s / 3600 % 24,
        s / 60 % 60,
        s % 60
    )
}

/// Texto de respuesta a una orden que no necesita la base de datos.
pub fn responder(orden: &Orden, info: &InfoConsola) -> String {
    match orden {
        Orden::Ayuda => AYUDA.into(),
        Orden::Estado => format!(
            "amaSón {} · entorno {}\r\nMódulos activos: {}\r\nEn marcha desde hace {}\r\n",
            info.version,
            info.entorno,
            lista_modulos(info),
            duracion_legible(info.inicio.elapsed())
        ),
        Orden::Modulos => format!("{}\r\n", lista_modulos(info)),
        Orden::Vacia => String::new(),
        Orden::Desconocida(t) => format!("No conozco «{t}». Escribe «ayuda».\r\n"),
        Orden::Bd | Orden::Salir => String::new(),
    }
}

fn lista_modulos(info: &InfoConsola) -> String {
    if info.modulos.is_empty() {
        "ninguno además del núcleo".into()
    } else {
        info.modulos.join(", ")
    }
}

async fn comprobar_bd(pool: &PoolBd) -> String {
    match tokio::time::timeout(ESPERA_BD, nucleo::bd::comprobar(pool)).await {
        Ok(Ok(())) => "Base de datos: responde.\r\n".into(),
        // El detalle del fallo puede llevar nombres de equipo o usuario: va al registro, no aquí.
        Ok(Err(e)) => {
            tracing::warn!(error = %e, "consola: la base de datos no responde");
            "Base de datos: no responde (detalle en el registro del servidor).\r\n".into()
        }
        Err(_) => "Base de datos: no responde a tiempo.\r\n".into(),
    }
}

/// Acepta conexiones hasta que el proceso termina.
pub async fn atender(oyente: TcpListener, info: Arc<InfoConsola>, pool: PoolBd) {
    let cupo = Arc::new(Semaphore::new(MAX_CONEXIONES));
    loop {
        let (mut flujo, origen) = match oyente.accept().await {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(error = %e, "consola: no se pudo aceptar una conexión");
                continue;
            }
        };
        let Ok(permiso) = cupo.clone().try_acquire_owned() else {
            let _ = flujo
                .write_all(b"Demasiadas conexiones; prueba luego.\r\n")
                .await;
            continue;
        };
        tracing::info!(%origen, "consola: conexión abierta");
        let info = info.clone();
        let pool = pool.clone();
        tokio::spawn(async move {
            if let Err(e) = sesion(flujo, &info, &pool).await {
                tracing::debug!(error = %e, "consola: conexión cerrada con error");
            }
            tracing::info!(%origen, "consola: conexión cerrada");
            drop(permiso);
        });
    }
}

async fn sesion(mut flujo: TcpStream, info: &InfoConsola, pool: &PoolBd) -> std::io::Result<()> {
    flujo
        .write_all(
            format!(
                "Consola de diagnóstico de amaSón {} (solo lectura). Escribe «ayuda».\r\namason> ",
                info.version
            )
            .as_bytes(),
        )
        .await?;
    let mut filtro = FiltroTelnet::default();
    let mut linea: Vec<u8> = Vec::with_capacity(MAX_LINEA);
    let mut bufer = [0u8; 512];
    loop {
        let leidos = match tokio::time::timeout(INACTIVIDAD, flujo.read(&mut bufer)).await {
            Ok(r) => r?,
            Err(_) => {
                flujo
                    .write_all(b"\r\nSin actividad; hasta luego.\r\n")
                    .await?;
                return Ok(());
            }
        };
        if leidos == 0 {
            return Ok(());
        }
        for &b in &bufer[..leidos] {
            let Some(b) = filtro.filtrar(b) else { continue };
            match b {
                b'\n' => {
                    let texto = String::from_utf8_lossy(&linea).into_owned();
                    linea.clear();
                    let orden = Orden::interpretar(&texto);
                    let respuesta = match &orden {
                        Orden::Salir => {
                            flujo.write_all(b"Hasta luego.\r\n").await?;
                            return Ok(());
                        }
                        Orden::Bd => comprobar_bd(pool).await,
                        otra => responder(otra, info),
                    };
                    flujo.write_all(respuesta.as_bytes()).await?;
                    flujo.write_all(b"amason> ").await?;
                }
                b'\r' | 0 => {}
                _ if linea.len() >= MAX_LINEA => {
                    linea.clear();
                    flujo
                        .write_all(b"\r\nOrden demasiado larga; descartada.\r\namason> ")
                        .await?;
                }
                _ => linea.push(b),
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use nucleo::config::ConfigBd;

    fn info() -> InfoConsola {
        InfoConsola {
            version: "0.1.0",
            entorno: "desarrollo".into(),
            modulos: vec!["ident".into(), "docs".into()],
            inicio: Instant::now(),
        }
    }

    #[test]
    fn interpreta_ordenes() {
        assert_eq!(Orden::interpretar(" ESTADO \r"), Orden::Estado);
        assert_eq!(Orden::interpretar("módulos"), Orden::Modulos);
        assert_eq!(Orden::interpretar("quit"), Orden::Salir);
        assert_eq!(Orden::interpretar(""), Orden::Vacia);
        assert!(matches!(
            Orden::interpretar("drop table"),
            Orden::Desconocida(_)
        ));
    }

    #[test]
    fn filtra_negociacion_telnet() {
        // IAC DO ECHO, «ab», IAC SB 24 0 IAC SE, IAC IAC (un 255 literal), «c».
        let entrada = [
            255, 253, 1, b'a', b'b', 255, 250, 24, 0, 255, 240, 255, 255, b'c',
        ];
        let mut f = FiltroTelnet::default();
        let salida: Vec<u8> = entrada.iter().filter_map(|&b| f.filtrar(b)).collect();
        assert_eq!(salida, vec![b'a', b'b', 255, b'c']);
    }

    #[test]
    fn estado_sin_datos_de_negocio() {
        let t = responder(&Orden::Estado, &info());
        assert!(t.contains("0.1.0") && t.contains("ident, docs") && t.contains("desarrollo"));
    }

    #[tokio::test]
    async fn sesion_completa_por_tcp() {
        let oyente = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("puerto libre");
        let dir = oyente.local_addr().expect("dirección");
        // Pool perezoso hacia un puerto sin servidor: `bd` debe decir que no responde.
        let pool = nucleo::bd::crear_pool(&ConfigBd {
            url: "mysql://u:p@127.0.0.1:9/nada".into(),
            max_conexiones: 1,
            segundos_espera: 1,
        })
        .expect("pool perezoso");
        tokio::spawn(atender(oyente, Arc::new(info()), pool));

        let mut c = TcpStream::connect(dir).await.expect("conexión");
        c.write_all(&[255, 251, 24]).await.expect("negociación"); // IAC WILL TERMINAL-TYPE
        c.write_all(b"estado\r\nbd\r\nsalir\r\n")
            .await
            .expect("escritura");
        let mut todo = String::new();
        tokio::time::timeout(Duration::from_secs(10), c.read_to_string(&mut todo))
            .await
            .expect("a tiempo")
            .expect("lectura");
        assert!(todo.contains("solo lectura"), "{todo}");
        assert!(todo.contains("Módulos activos: ident, docs"), "{todo}");
        assert!(todo.contains("Base de datos: no responde"), "{todo}");
        assert!(todo.ends_with("Hasta luego.\r\n"), "{todo}");
    }

    // --- Casos del plan de pruebas (bloque de David, `pruebas/modulos/nucleo-servidor.md`).

    /// Pool perezoso hacia un puerto sin servidor.
    fn pool_sin_bd() -> PoolBd {
        nucleo::bd::crear_pool(&ConfigBd {
            url: "mysql://usuaria:secreta@127.0.0.1:9/nada".into(),
            max_conexiones: 1,
            segundos_espera: 1,
        })
        .expect("pool perezoso")
    }

    async fn consola(pool: PoolBd) -> std::net::SocketAddr {
        let oyente = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("puerto libre");
        let dir = oyente.local_addr().expect("dirección");
        tokio::spawn(atender(oyente, Arc::new(info()), pool));
        dir
    }

    /// Lee hasta que aparece `fin` o pasan 5 s.
    async fn leer_hasta(c: &mut TcpStream, fin: &str) -> String {
        let mut todo = Vec::new();
        let mut bufer = [0u8; 1024];
        let limite = tokio::time::Instant::now() + Duration::from_secs(5);
        while !String::from_utf8_lossy(&todo).contains(fin) {
            match tokio::time::timeout_at(limite, c.read(&mut bufer)).await {
                Ok(Ok(0)) | Err(_) => break,
                Ok(Ok(n)) => todo.extend_from_slice(&bufer[..n]),
                Ok(Err(e)) => panic!("lectura: {e}"),
            }
        }
        String::from_utf8_lossy(&todo).into_owned()
    }

    async fn conversar(dir: std::net::SocketAddr, entrada: &[u8]) -> String {
        let mut c = TcpStream::connect(dir).await.expect("conexión");
        c.write_all(entrada).await.expect("escritura");
        let mut todo = String::new();
        tokio::time::timeout(Duration::from_secs(10), c.read_to_string(&mut todo))
            .await
            .expect("a tiempo")
            .expect("lectura");
        todo
    }

    #[tokio::test]
    async fn d03_ayuda_modulos_y_estado_responden() {
        // T-NUC-D03
        let dir = consola(pool_sin_bd()).await;
        let todo = conversar(dir, b"ayuda\r\nMODULOS\r\n?\r\n\r\nsalir\r\n").await;
        for orden in ["ayuda", "estado", "modulos", "bd", "salir"] {
            assert!(
                todo.contains(&format!("\n{orden} ")),
                "falta «{orden}»: {todo}"
            );
        }
        assert!(todo.contains("ident, docs\r\n"), "{todo}");
        assert_eq!(todo.matches("amason> ").count(), 5, "{todo}");
        let estado = responder(&Orden::Estado, &info());
        assert!(
            estado.contains("En marcha desde hace 0 d 00:00:0"),
            "{estado}"
        );
    }

    #[test]
    fn d03_tiempo_en_marcha_legible() {
        assert_eq!(duracion_legible(Duration::from_secs(0)), "0 d 00:00:00");
        assert_eq!(
            duracion_legible(Duration::from_secs(86_400 + 3_600 + 61)),
            "1 d 01:01:01"
        );
    }

    #[tokio::test]
    async fn d03_bd_responde_con_la_base_de_datos_real() {
        // T-NUC-D03 con MariaDB de verdad (solo si existe `AMASON_BD_URL_PRUEBAS`).
        let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") else {
            return;
        };
        let pool = nucleo::bd::crear_pool(&ConfigBd {
            url,
            max_conexiones: 1,
            segundos_espera: 5,
        })
        .expect("pool");
        let dir = consola(pool).await;
        let todo = conversar(dir, b"bd\r\nsalir\r\n").await;
        assert!(todo.contains("Base de datos: responde."), "{todo}");
    }

    #[tokio::test]
    async fn d04_ninguna_orden_muestra_secretos_ni_ejecuta_nada() {
        // T-NUC-D04: órdenes que parecen peligrosas son «desconocidas», el eco se corta a 40
        // caracteres y el fallo de la BD no enseña la URL ni el usuario.
        let dir = consola(pool_sin_bd()).await;
        let largo = format!("drop table ident_usuario; {}", "x".repeat(100));
        let entrada = format!("{largo}\r\nset modulos=\r\nshutdown\r\nbd\r\nmodulos\r\nsalir\r\n");
        let todo = conversar(dir, entrada.as_bytes()).await;
        assert_eq!(todo.matches("No conozco «").count(), 3, "{todo}");
        assert!(!todo.contains(&largo), "el eco debe ir recortado: {todo}");
        assert!(todo.contains("Base de datos: no responde"), "{todo}");
        for secreto in ["secreta", "usuaria", "mysql://", "127.0.0.1:9"] {
            assert!(!todo.contains(secreto), "muestra «{secreto}»: {todo}");
        }
        assert!(
            todo.contains("ident, docs\r\n"),
            "los módulos siguen igual: {todo}"
        );
    }

    #[tokio::test]
    async fn d05_limite_de_conexiones() {
        // T-NUC-D05: la quinta conexión se rechaza; al cerrar una, entra otra.
        let dir = consola(pool_sin_bd()).await;
        let mut abiertas = Vec::new();
        for _ in 0..MAX_CONEXIONES {
            let mut c = TcpStream::connect(dir).await.expect("conexión");
            let saludo = leer_hasta(&mut c, "amason> ").await;
            assert!(saludo.contains("solo lectura"), "{saludo}");
            abiertas.push(c);
        }
        let mut sobrante = TcpStream::connect(dir).await.expect("conexión");
        let mut texto = String::new();
        tokio::time::timeout(Duration::from_secs(5), sobrante.read_to_string(&mut texto))
            .await
            .expect("a tiempo")
            .expect("lectura");
        assert_eq!(texto, "Demasiadas conexiones; prueba luego.\r\n");

        let mut primera = abiertas.remove(0);
        primera.write_all(b"salir\r\n").await.expect("salir");
        leer_hasta(&mut primera, "Hasta luego.").await;
        drop(primera);
        tokio::time::sleep(Duration::from_millis(200)).await;
        let mut nueva = TcpStream::connect(dir).await.expect("conexión");
        let saludo = leer_hasta(&mut nueva, "amason> ").await;
        assert!(saludo.contains("solo lectura"), "{saludo}");
    }

    #[tokio::test]
    async fn d05_una_linea_demasiado_larga_se_descarta() {
        // T-NUC-D05: la línea larga se descarta y la consola sigue atendiendo.
        let dir = consola(pool_sin_bd()).await;
        let mut entrada = vec![b'a'; MAX_LINEA];
        entrada.extend_from_slice(b"b\r\nmodulos\r\nsalir\r\n");
        let todo = conversar(dir, &entrada).await;
        assert!(
            todo.contains("Orden demasiado larga; descartada."),
            "{todo}"
        );
        assert!(todo.contains("ident, docs\r\n"), "{todo}");
        assert!(todo.ends_with("Hasta luego.\r\n"), "{todo}");
    }
}
