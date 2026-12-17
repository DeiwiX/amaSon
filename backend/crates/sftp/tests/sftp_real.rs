//! Servidor SFTP de documentos de principio a fin (RF-141, PI-117), con un cliente SSH real y
//! contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); los usuarios, las
//! carpetas y los documentos de prueba se borran al empezar y al terminar, y los ficheros y la
//! clave del servidor van a un directorio temporal.

use std::net::SocketAddr;
use std::sync::Arc;

use chrono::Utc;
use docs::almacen::Almacen;
use ident::ModuloIdent;
use ident::repositorio::{TipoSesion, TipoUsuario};
use ident::servicio::{NuevoUsuario, Origen, ServicioIdent};
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::registro::RegistroModulos;
use russh::client;
use russh::keys::PublicKeyOrCertificate;
use russh_sftp::client::SftpSession;
use sqlx::MySqlPool;

const CLAVE_INICIAL: &str = "clave-inicial-de-prueba";
const CLAVE_NUEVA: &str = "otra-clave-bastante-larga";
const CARPETA: &str = "Prueba sftp contratos";

async fn limpiar(pool: &MySqlPool) {
    for sql in [
        "DELETE d FROM docs_documento d JOIN docs_carpeta c ON c.id = d.carpeta_id \
         WHERE c.nombre LIKE 'Prueba sftp%' OR c.carpeta_padre_id IN \
         (SELECT id FROM (SELECT id FROM docs_carpeta WHERE nombre LIKE 'Prueba sftp%') x)",
        "DELETE FROM docs_carpeta WHERE carpeta_padre_id IN \
         (SELECT id FROM (SELECT id FROM docs_carpeta WHERE nombre LIKE 'Prueba sftp%') x)",
        "DELETE FROM docs_carpeta WHERE nombre LIKE 'Prueba sftp%'",
        "DELETE p FROM docs_privilegio p JOIN ident_usuario u ON u.id = p.usuario_id \
         WHERE u.login LIKE 'prueba-sftp-%@amason.example'",
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login LIKE 'prueba-sftp-%@amason.example'",
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-sftp-%@amason.example'",
    ] {
        sqlx::query(sql).execute(pool).await.expect("limpieza");
    }
}

fn origen() -> Origen<'static> {
    Origen {
        tipo: TipoSesion::Aplicacion,
        ip: Some("127.0.0.1"),
        agente: Some("prueba"),
    }
}

/// Primer acceso: cambia la contraseña inicial, como haría la aplicación.
async fn cambiar_clave(ident: &ServicioIdent, login: &str) {
    let ahora = Utc::now();
    let s = ident
        .iniciar_sesion(login, CLAVE_INICIAL, origen(), ahora)
        .await
        .expect("sesión");
    let valida = ident.validar_sesion(&s.token, ahora).await.expect("válida");
    ident
        .cambiar_clave(&valida, CLAVE_INICIAL, CLAVE_NUEVA, ahora)
        .await
        .expect("cambio de contraseña");
}

struct Cliente;

impl client::Handler for Cliente {
    type Error = russh::Error;

    async fn check_server_key(&mut self, _: &PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

/// Conecta por SSH. `None` si el servidor rechaza la contraseña.
async fn conectar(direccion: SocketAddr, login: &str, clave: &str) -> Option<SftpSession> {
    let config = Arc::new(client::Config::default());
    let mut sesion = client::connect(config, direccion, Cliente)
        .await
        .expect("conexión SSH");
    let auth = sesion
        .authenticate_password(login, clave)
        .await
        .expect("autenticación");
    if !auth.success() {
        return None;
    }
    let canal = sesion.channel_open_session().await.expect("canal");
    canal
        .request_subsystem(true, "sftp")
        .await
        .expect("subsistema");
    let sftp = SftpSession::new(canal.into_stream()).await.expect("SFTP");
    // La sesión SSH se cierra al soltar el manejador; la prueba la mantiene viva.
    std::mem::forget(sesion);
    Some(sftp)
}

async fn nombres(sftp: &SftpSession, ruta: &str) -> Vec<String> {
    let mut v: Vec<String> = sftp
        .read_dir(ruta)
        .await
        .expect("listado")
        .map(|e| e.file_name().to_string())
        .collect();
    v.sort();
    v
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn documentos_por_sftp() {
    let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") else {
        eprintln!("AMASON_BD_URL_PRUEBAS no definida: prueba omitida");
        return;
    };
    let pool = bd::crear_pool(&ConfigBd {
        url,
        max_conexiones: 4,
        segundos_espera: 5,
    })
    .expect("pool");
    let mut registro = RegistroModulos::new();
    registro.registrar(ModuloIdent).expect("ident");
    registro.registrar(docs::ModuloDocs).expect("docs");
    let activos = registro
        .resolver(&["ident".to_string(), "docs".to_string()])
        .expect("resuelve");
    bd::migrar(&pool, &activos).await.expect("migra");
    limpiar(&pool).await;

    // --- Usuarios: superadministrador, vendedor y comprador.
    let ident = ServicioIdent::new(pool.clone());
    let root = "prueba-sftp-root@amason.example";
    ident
        .crear_primer_superadministrador(root, "Raíz de prueba", CLAVE_INICIAL)
        .await
        .expect("primer superadministrador");
    let s = ident
        .iniciar_sesion(root, CLAVE_INICIAL, origen(), Utc::now())
        .await
        .expect("sesión");
    let actor_root = ident
        .validar_sesion(&s.token, Utc::now())
        .await
        .expect("válida")
        .sujeto;
    let vendedor = "prueba-sftp-vende@amason.example";
    let comprador = "prueba-sftp-compra@amason.example";
    for (login, rol, departamento) in [(vendedor, "VENTAS", "VENT"), (comprador, "COMPRAS", "COMP")]
    {
        ident
            .crear_usuario(
                &actor_root,
                &NuevoUsuario {
                    login,
                    nombre_visible: "Prueba",
                    tipo: TipoUsuario::Interno,
                    rol,
                    departamento: Some(departamento),
                    clave_inicial: CLAVE_INICIAL,
                },
            )
            .await
            .expect("alta");
    }

    // --- Servidor en un puerto libre, con la clave de host recién generada.
    let temporal = std::env::temp_dir().join(format!("amason-sftp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temporal);
    std::fs::create_dir_all(&temporal).expect("directorio temporal");
    let ruta_clave = temporal.join("clave_host");
    let clave = sftp::clave_del_servidor(&ruta_clave).expect("clave generada");
    let otra = sftp::clave_del_servidor(&ruta_clave).expect("clave leída");
    assert_eq!(
        clave.public_key(),
        otra.public_key(),
        "se reutiliza la clave"
    );
    let oyente = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("puerto");
    let direccion = oyente.local_addr().expect("dirección");
    let servidor = sftp::ServidorSftp::new(pool.clone(), Almacen::new(temporal.join("docs")));
    tokio::spawn(servidor.servir(oyente, sftp::configuracion(clave)));

    // --- Con la contraseña inicial no se entra: primero hay que cambiarla en la aplicación.
    assert!(conectar(direccion, vendedor, CLAVE_INICIAL).await.is_none());
    cambiar_clave(&ident, vendedor).await;
    cambiar_clave(&ident, comprador).await;
    assert!(
        conectar(direccion, vendedor, "no-es-la-clave")
            .await
            .is_none()
    );

    // --- La carpeta raíz la crea la administración y ventas la gestiona (RF-149).
    let docs_servicio =
        docs::servicio::ServicioDocs::new(pool.clone(), Almacen::new(temporal.join("docs")));
    let raiz = docs_servicio
        .crear_carpeta(
            &actor_root,
            &docs::carpetas::NuevaCarpeta {
                nombre: CARPETA,
                carpeta_padre_id: None,
                departamento: Some("VENT"),
            },
        )
        .await
        .expect("carpeta raíz");
    docs_servicio
        .asignar_privilegio(
            &actor_root,
            raiz,
            docs::asignaciones::NuevoDestinatario::Rol {
                rol: "VENTAS",
                departamento: Some("VENT"),
            },
            docs::privilegios::Nivel::Gestionar,
        )
        .await
        .expect("privilegio");

    // --- El vendedor solo ve lo que le dan sus privilegios.
    let v = conectar(direccion, vendedor, CLAVE_NUEVA)
        .await
        .expect("entra el vendedor");
    assert_eq!(v.canonicalize(".").await.expect("realpath"), "/");
    assert_eq!(nombres(&v, "/").await, vec!["VENT"]);
    // Una carpeta raíz nueva solo la crea la administración.
    assert!(
        v.create_dir(format!("/VENT/{CARPETA} propia"))
            .await
            .is_err()
    );

    // --- Sube un documento a su carpeta.
    let carpeta = format!("/VENT/{CARPETA}");
    v.create_dir(format!("{carpeta}/2026"))
        .await
        .expect("subcarpeta");
    let fichero = format!("{carpeta}/contrato.txt");
    v.write(&fichero, b"primera version").await.expect("subida");
    assert_eq!(
        v.read(&fichero).await.expect("descarga"),
        b"primera version"
    );
    let meta = v.metadata(&fichero).await.expect("stat");
    assert_eq!(meta.size, Some(15));
    assert!(meta.is_regular());

    // --- Escribir con el mismo nombre crea una versión nueva, no lo sobrescribe (RNF-08).
    v.write(&fichero, b"segunda version, mas larga")
        .await
        .expect("nueva versión");
    assert_eq!(
        v.read(&fichero).await.expect("descarga"),
        b"segunda version, mas larga"
    );
    let versiones: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM docs_version v JOIN docs_documento d ON d.id = v.documento_id \
         JOIN docs_carpeta c ON c.id = d.carpeta_id WHERE c.nombre = ? AND d.nombre = ?",
    )
    .bind(CARPETA)
    .bind("contrato.txt")
    .fetch_one(&pool)
    .await
    .expect("versiones");
    assert_eq!(versiones, 2);

    // --- Mover a la subcarpeta y renombrar a la vez.
    let movido = format!("{carpeta}/2026/contrato-firmado.txt");
    v.rename(&fichero, &movido).await.expect("rename");
    assert_eq!(nombres(&v, &carpeta).await, vec!["2026"]);
    assert_eq!(
        nombres(&v, &format!("{carpeta}/2026")).await,
        vec!["contrato-firmado.txt"]
    );

    // --- El comprador no ve ventas ni puede escribir allí: para él esas rutas no existen.
    let c = conectar(direccion, comprador, CLAVE_NUEVA)
        .await
        .expect("entra el comprador");
    assert!(nombres(&c, "/").await.is_empty());
    assert!(c.read(&movido).await.is_err());
    assert!(
        c.write(format!("{carpeta}/intruso.txt"), b"x")
            .await
            .is_err()
    );
    assert!(c.create_dir(format!("/VENT/{CARPETA} 2")).await.is_err());
    // Crear una carpeta raíz sin ser de la administración se rechaza y queda en la auditoría (RF-106).
    let denegados: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
         WHERE u.login = ? AND a.resultado = 'denegado'",
    )
    .bind(comprador)
    .fetch_one(&pool)
    .await
    .expect("auditoría");
    assert!(denegados >= 1, "sin apuntes de denegación");

    // --- Borrar manda a la papelera: desaparece del árbol pero no se pierde (RNF-08).
    v.remove_file(&movido).await.expect("rm");
    assert!(nombres(&v, &format!("{carpeta}/2026")).await.is_empty());
    let en_papelera: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM docs_documento WHERE nombre = 'contrato-firmado.txt' \
         AND en_papelera_desde IS NOT NULL",
    )
    .fetch_one(&pool)
    .await
    .expect("papelera");
    assert_eq!(en_papelera, 1);
    v.remove_dir(format!("{carpeta}/2026"))
        .await
        .expect("rmdir");
    assert!(nombres(&v, &carpeta).await.is_empty());

    limpiar(&pool).await;
    let _ = std::fs::remove_dir_all(&temporal);
}
